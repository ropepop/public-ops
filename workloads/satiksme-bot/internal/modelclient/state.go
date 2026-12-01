package modelclient

import (
	"bytes"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"math"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"time"
)

const modelStateVersion = 4

type ModelLimits struct {
	RPM             int64 `json:"rpm"`
	TPM             int64 `json:"tpm"`
	RPD             int64 `json:"rpd"`
	ObservedPeakRPD int64 `json:"observedPeakRpd"`
	CatalogVerified bool  `json:"catalogIdVerifiedInExistingRuntime"`
}

type FreeTierEvidence struct {
	VerifiedAt     time.Time              `json:"verifiedAt"`
	ProjectID      string                 `json:"projectId"`
	BillingTier    string                 `json:"billingTier"`
	APIKeySHA256   string                 `json:"apiKeySha256"`
	Models         map[string]ModelLimits `json:"models"`
	ResearchPolicy struct {
		SharedFraction  float64 `json:"sharedProductionModelsFraction"`
		UnusedAllowance bool    `json:"unusedModelsMayUseRemainingFreeAllowance"`
	} `json:"researchPolicy"`
}

type ApprovedModel struct {
	ID            string `json:"id"`
	Parser        bool   `json:"parser"`
	Resolver      bool   `json:"resolver"`
	Qualification string `json:"qualification"`
}

type ModelUsage struct {
	Day                  string `json:"day"`
	Reservations         int64  `json:"reservations"`
	ResearchReservations int64  `json:"researchReservations"`
	// LegacyCapacity is a conservative allowance, never a claimed provider usage count.
	LegacyCapacity        int64          `json:"unmeteredProductionCapacityReserved"`
	LegacyMinuteUntil     time.Time      `json:"legacyMinuteUntil,omitempty"`
	RecentRequests        []ModelRequest `json:"recentRequests,omitempty"`
	PositiveInputReports  int64          `json:"positiveInputReports"`
	MaxInputTokensPerByte float64        `json:"maxInputTokensPerByte"`
	BlockedUntil          time.Time      `json:"blockedUntil"`
	BlockReason           string         `json:"blockReason,omitempty"`
}

type ModelRequest struct {
	SentAt      time.Time `json:"sentAt"`
	InputBytes  int64     `json:"inputBytes"`
	InputTokens int64     `json:"inputTokens"`
	Settled     bool      `json:"settled"`
}

type ModelState struct {
	Version          int                       `json:"version"`
	ProjectID        string                    `json:"projectId"`
	Approved         []ApprovedModel           `json:"approvedPool"`
	Usage            map[string]*ModelUsage    `json:"usage"`
	NextGenerationAt time.Time                 `json:"nextGenerationAt"`
	LegacyUnmetered  bool                      `json:"legacyProductionUnmetered"`
	ResearchCycles   map[string]*ResearchCycle `json:"researchCycles,omitempty"`
	CorpusRuns       map[string]*CorpusRun     `json:"corpusRuns,omitempty"`
	Catalog          CatalogState              `json:"catalog"`
}

type CatalogState struct {
	CheckedAt time.Time `json:"checkedAt"`
	NextCheck time.Time `json:"nextCheck"`
	ErrorCode string    `json:"errorCode,omitempty"`
	Pending   []string  `json:"pendingQualification"`
}

type ResearchCycle struct {
	Submissions int                       `json:"submissions"`
	Phases      map[string]*ResearchPhase `json:"phases"`
}
type ResearchPhase struct {
	Kind        string         `json:"kind"`
	Limit       int            `json:"limit"`
	Submissions int            `json:"submissions"`
	Fingerprint string         `json:"fingerprint"`
	Jobs        map[string]int `json:"jobs,omitempty"`
}
type CorpusRun struct {
	Spec        Run                   `json:"spec"`
	Submissions int                   `json:"submissions"`
	Jobs        map[string]*CorpusJob `json:"jobs"`
}
type CorpusJob struct {
	InputSHA256 string `json:"inputSha256"`
	Submissions int    `json:"submissions"`
}

type modelStateOwner struct{ dir, keyHash string }

func newModelStateOwner(dir, key string) *modelStateOwner {
	sum := sha256.Sum256([]byte(key))
	return &modelStateOwner{dir: dir, keyHash: hex.EncodeToString(sum[:])}
}

func pacificDay(now time.Time) (string, time.Time) {
	zone, err := time.LoadLocation("America/Los_Angeles")
	if err != nil {
		return "", time.Time{}
	}
	local := now.In(zone)
	y, m, d := local.Date()
	return local.Format("2006-01-02"), time.Date(y, m, d+1, 0, 0, 0, 0, zone).UTC()
}

func deferredModel(code string, at time.Time) *Error {
	return &Error{Kind: "deferred", Reason: code, Message: code, RetryAt: at}
}

func (s *modelStateOwner) update(ctx context.Context, fn func(*ModelState, FreeTierEvidence, time.Time) *Error) *Error {
	if ctx.Err() != nil {
		return ContextError(ctx)
	}
	if s.dir == "" {
		return OtherCode("free_tier_unverified", "private model state directory is required")
	}
	if err := os.MkdirAll(s.dir, 0750); err != nil {
		return OtherCode("model_state_unavailable", "private model state directory is unavailable")
	}
	lock, err := os.OpenFile(filepath.Join(s.dir, "runtime.lock"), os.O_CREATE|os.O_RDWR, 0640)
	if err != nil {
		return OtherCode("model_state_unavailable", "private model lock is unavailable")
	}
	defer lock.Close()
	for {
		err = syscall.Flock(int(lock.Fd()), syscall.LOCK_EX|syscall.LOCK_NB)
		if err == nil {
			break
		}
		if !errors.Is(err, syscall.EWOULDBLOCK) {
			return OtherCode("model_state_unavailable", "private model lock is unavailable")
		}
		if failure := Sleep(ctx, 10*time.Millisecond); failure != nil {
			return failure
		}
	}
	defer syscall.Flock(int(lock.Fd()), syscall.LOCK_UN)
	if ctx.Err() != nil {
		return ContextError(ctx)
	}
	var proof FreeTierEvidence
	raw, err := os.ReadFile(filepath.Join(s.dir, "free-tier-evidence.json"))
	if err != nil || json.Unmarshal(raw, &proof) != nil || proof.ProjectID == "" || proof.BillingTier != "Free" || proof.APIKeySHA256 != s.keyHash || proof.VerifiedAt.IsZero() {
		return OtherCode("free_tier_unverified", "verified Free project evidence must match the effective model key")
	}
	if proof.ResearchPolicy.SharedFraction <= 0 || proof.ResearchPolicy.SharedFraction > 0.2 {
		return OtherCode("free_tier_unverified", "research shared allowance must be verified and at most twenty percent")
	}
	path := filepath.Join(s.dir, "runtime.json")
	state := ModelState{Version: modelStateVersion, ProjectID: proof.ProjectID, Usage: map[string]*ModelUsage{}, LegacyUnmetered: true}
	raw, err = os.ReadFile(path)
	if err == nil {
		if json.Unmarshal(raw, &state) != nil || state.Version < 1 || state.Version > modelStateVersion || state.ProjectID != proof.ProjectID || state.Usage == nil {
			return OtherCode("model_state_invalid", "private model state is invalid; it was not reset")
		}
	} else if !errors.Is(err, os.ErrNotExist) {
		return OtherCode("model_state_unavailable", "private model state cannot be read")
	} else if profile, ok := proof.Models["gemma-4-31b-it"]; ok && profile.CatalogVerified {
		state.Approved = []ApprovedModel{{ID: "gemma-4-31b-it", Parser: true, Resolver: true, Qualification: "legacy_baseline"}}
	}
	for _, usage := range state.Usage {
		if usage == nil {
			continue
		}
		if usage.PositiveInputReports < 0 || usage.MaxInputTokensPerByte < 0 || usage.PositiveInputReports > 0 && usage.MaxInputTokensPerByte <= 0 {
			return OtherCode("model_state_invalid", "saved model usage reports are invalid; they were not reset")
		}
		for _, request := range usage.RecentRequests {
			if request.SentAt.IsZero() || request.InputBytes <= 0 || request.InputTokens <= 0 {
				return OtherCode("model_state_invalid", "saved model send reservation is invalid; it was not reset")
			}
		}
	}
	if e := s.validatePool(state.Approved, proof); e != nil {
		return e
	}

	now := time.Now().UTC()
	if state.Version < modelStateVersion {
		var legacy struct {
			Usage map[string]struct {
				MinuteAt, LastActivityAt, PendingUntil time.Time
				MinuteRequests                         int64
				MinuteInput                            int64 `json:"minuteInputTokensReserved"`
			}
		}
		if json.Unmarshal(raw, &legacy) != nil {
			return OtherCode("model_state_invalid", "legacy model state cannot be migrated")
		}
		// V1/v2 first anchors cannot date later or already-reserved sends; v3 retains its recorded cutoff.
		for id, usage := range state.Usage {
			old := legacy.Usage[id]
			if usage != nil && (old.MinuteRequests > 0 || old.MinuteInput > 0 || !old.PendingUntil.IsZero()) {
				until := maxTime(maxTime(old.LastActivityAt, old.MinuteAt).Add(time.Minute), old.PendingUntil)
				if state.Version < 3 {
					until = maxTime(until, now.Add(maxJobTimeout+time.Minute))
				}
				if until.After(now) {
					usage.LegacyMinuteUntil = until
				}
			}
		}
		state.Version = modelStateVersion
	}
	result := fn(&state, proof, now)
	data, err := json.MarshalIndent(state, "", "  ")
	if err != nil {
		return OtherCode("model_state_unavailable", "private model state cannot be encoded")
	}
	data = append(data, '\n')
	if bytes.Equal(data, raw) {
		if info, err := os.Lstat(path); err == nil && info.Mode() == 0640 {
			return result
		}
	}
	file, err := os.CreateTemp(s.dir, ".runtime-*")
	if err != nil {
		return OtherCode("model_state_unavailable", "private model state cannot be saved")
	}
	defer os.Remove(file.Name())
	if err = file.Chmod(0640); err == nil {
		_, err = file.Write(data)
	}
	if err == nil {
		err = file.Sync()
	}
	closeErr := file.Close()
	if err == nil {
		err = closeErr
	}
	if err == nil {
		err = os.Rename(file.Name(), path)
	}
	if err == nil {
		directory, openErr := os.Open(s.dir)
		if openErr != nil {
			err = openErr
		} else {
			err = directory.Sync()
			directory.Close()
		}
	}
	if err != nil {
		return OtherCode("model_state_unavailable", "private model state was not durably saved")
	}
	return result
}

func modelUsage(state *ModelState, id string, now time.Time) (*ModelUsage, time.Time) {
	day, reset := pacificDay(now)
	usage := state.Usage[id]
	if usage == nil || usage.Day != day {
		previous := usage
		usage = &ModelUsage{Day: day}
		if previous != nil {
			usage.LegacyMinuteUntil, usage.RecentRequests = previous.LegacyMinuteUntil, previous.RecentRequests
			usage.PositiveInputReports = previous.PositiveInputReports
			usage.MaxInputTokensPerByte = previous.MaxInputTokensPerByte
			usage.BlockedUntil, usage.BlockReason = previous.BlockedUntil, previous.BlockReason
		}
		// The old live owner is unmetered during research. Reserve its full 25-hour worst case separately.
		if state.LegacyUnmetered && strings.HasPrefix(id, "gemma-") {
			usage.LegacyCapacity = 4000
		}
		state.Usage[id] = usage
	}
	return usage, reset
}

func (usage *ModelUsage) expireMinute(now time.Time) {
	requests := usage.RecentRequests[:0]
	for _, request := range usage.RecentRequests {
		// Keep pending receipt identities through the job bound, without extending their 60-second quota window.
		retention := time.Minute
		if !request.Settled {
			retention = maxJobTimeout
		}
		if request.SentAt.Add(retention).After(now) {
			requests = append(requests, request)
		}
	}
	usage.RecentRequests = requests
}

func minuteInputLimit(limits ModelLimits) int64 {
	return limits.TPM/10*9 + limits.TPM%10*9/10
}

func (usage *ModelUsage) inputEstimate(inputBytes int64) int64 {
	if usage.PositiveInputReports < 5 {
		return (inputBytes + 1) / 2
	}
	estimate := math.Ceil(float64(inputBytes) * usage.MaxInputTokensPerByte * 1.25)
	if estimate >= math.MaxInt64 {
		return math.MaxInt64
	}
	return max(1, int64(estimate))
}

func (usage *ModelUsage) minuteRetry(now time.Time, limits ModelLimits, input int64) time.Time {
	at := now
	for {
		requests, tokens, blocked := int64(0), input, false
		var next time.Time
		for _, request := range usage.RecentRequests {
			end := request.SentAt.Add(time.Minute)
			if !end.After(at) {
				continue
			}
			requests++
			if request.InputTokens > minuteInputLimit(limits)-tokens {
				blocked = true
			} else {
				tokens += request.InputTokens
			}
			if next.IsZero() || end.Before(next) {
				next = end
			}
		}
		if requests < limits.RPM && !blocked {
			if usage.LegacyMinuteUntil.After(at) {
				return usage.LegacyMinuteUntil
			}
			if at.After(now) {
				return at
			}
			return time.Time{}
		}
		at = next
	}
}

func researchAllowance(state *ModelState, proof FreeTierEvidence, id string) int64 {
	limits := proof.Models[id]
	shared := state.LegacyUnmetered && strings.HasPrefix(id, "gemma-")
	if !state.LegacyUnmetered {
		for _, model := range state.Approved {
			if model.ID == id && (model.Parser || model.Resolver) {
				shared = true
				break
			}
		}
	}
	if !shared && proof.ResearchPolicy.UnusedAllowance {
		return limits.RPD
	}
	return int64(math.Floor(float64(limits.RPD) * proof.ResearchPolicy.SharedFraction))
}

func (s *modelStateOwner) candidates(ctx context.Context, role string, run Run, qualification string) ([]ApprovedModel, *Error) {
	var ids []ApprovedModel
	err := s.update(ctx, func(state *ModelState, proof FreeTierEvidence, now time.Time) *Error {
		pinned := run.ParserModel
		if role == "resolve" {
			pinned = run.ResolverModel
		}
		if run.Purpose == "corpus" {
			if e := s.validateCorpus(state, run); e != nil {
				return e
			}
		}
		if run.Purpose == "research" {
			profile, ok := proof.Models[pinned]
			if !ok || !profile.CatalogVerified || profile.RPM <= 0 || profile.TPM <= 0 || profile.RPD <= 0 {
				return OtherCode("free_tier_unverified", "research model lacks verified free allowance and catalog identity")
			}
			ids = []ApprovedModel{{ID: pinned}}
			return nil
		}
		var earliest time.Time
		earliestCode := ""
		for _, candidate := range state.Approved {
			if role == "parse" && !candidate.Parser || role == "resolve" && !candidate.Resolver || pinned != "" && candidate.ID != pinned || qualification != "" && candidate.Qualification != qualification {
				continue
			}
			if run.Purpose == "production" && !s.validateQualification(candidate, &run) {
				continue
			}
			usage, reset := modelUsage(state, candidate.ID, now)
			usage.expireMinute(now)
			limits := proof.Models[candidate.ID]
			blocked := usage.BlockedUntil
			code := usage.BlockReason
			if usage.Reservations+usage.LegacyCapacity >= limits.RPD || run.Purpose == "production" && usage.ResearchReservations > int64(math.Floor(float64(limits.RPD)*proof.ResearchPolicy.SharedFraction)) {
				if reset.After(blocked) {
					blocked = reset
					code = "model_daily_allowance"
				}
			}
			if run.Purpose == "corpus" && usage.ResearchReservations >= researchAllowance(state, proof, candidate.ID) {
				if reset.After(blocked) {
					blocked = reset
					code = "research_daily_allowance"
				}
			}
			if minuteEnd := usage.minuteRetry(now, limits, 1); minuteEnd.After(blocked) {
				blocked = minuteEnd
				code = "model_minute_allowance"
			}
			if blocked.After(now) {
				if earliest.IsZero() || blocked.Before(earliest) {
					earliest = blocked
					earliestCode = code
				}
				continue
			}
			ids = append(ids, candidate)
		}
		if len(ids) == 0 {
			if earliest.IsZero() {
				return OtherCode("model_pool_unavailable", "no approved model is available for this role")
			}
			return deferredModel(earliestCode, earliest)
		}
		return nil
	})
	return ids, err
}

func (s *modelStateOwner) reserve(ctx context.Context, id string, run Run, inputBytes int64, delay time.Duration) (time.Time, int, int64, *Error) {
	var at time.Time
	var durableAttempt int
	var inputTokens int64
	err := s.update(ctx, func(state *ModelState, proof FreeTierEvidence, now time.Time) *Error {
		limits, ok := proof.Models[id]
		if !ok || !limits.CatalogVerified || limits.RPM <= 0 || limits.TPM <= 0 || limits.RPD <= 0 {
			return OtherCode("free_tier_unverified", "model has no verified free allowance")
		}
		inputTokens = (inputBytes + 1) / 2
		if usage := state.Usage[id]; usage != nil {
			inputTokens = usage.inputEstimate(inputBytes)
		}
		if inputTokens > minuteInputLimit(limits) {
			return OtherCode("model_input_capacity", "estimated model input exceeds the verified per-minute allowance")
		}
		_, ok = ctx.Deadline()
		if !ok {
			return OtherCode("model_deadline_required", "model reservation requires a bounded job deadline")
		}
		var cycle *ResearchCycle
		var phase *ResearchPhase
		var corpus *CorpusRun
		var corpusJob *CorpusJob
		if run.Purpose == "production" {
			qualified := false
			for _, candidate := range state.Approved {
				if candidate.ID == id && s.validateQualification(candidate, &run) {
					qualified = true
				}
			}
			if !qualified {
				return OtherCode("model_not_qualified", "running prompt differs from the approved model qualification")
			}
		}
		if run.Purpose == "corpus" {
			if e := s.validateCorpus(state, run); e != nil {
				return e
			}
			if state.CorpusRuns == nil {
				state.CorpusRuns = map[string]*CorpusRun{}
			}
			spec := run
			spec.JobID, spec.InputSHA256 = "", ""
			corpus = state.CorpusRuns[run.CorpusID]
			if corpus == nil {
				corpus = &CorpusRun{Spec: spec, Jobs: map[string]*CorpusJob{}}
				state.CorpusRuns[run.CorpusID] = corpus
			}
			if corpus.Spec != spec || corpus.Jobs == nil {
				return OtherCode("corpus_resume_mismatch", "corpus run differs from its durable reservation")
			}
			corpusJob = corpus.Jobs[run.JobID]
			if corpusJob != nil {
				durableAttempt = corpusJob.Submissions
				if corpusJob.InputSHA256 != run.InputSHA256 {
					return OtherCode("corpus_batch_mismatch", "corpus batch input changed after reservation")
				}
				if corpusJob.Submissions >= run.submissionLimit() {
					return OtherCode("corpus_batch_attempt_budget", "corpus batch generation allowance exhausted; earlier reservations remain used")
				}
			} else if len(corpus.Jobs) >= run.BatchLimit {
				return OtherCode("corpus_batch_allowance", "declared corpus batch bound exhausted")
			}
			if corpus.Submissions >= run.submissionLimit()*run.BatchLimit {
				return OtherCode("corpus_batch_allowance", "declared corpus submission bound exhausted")
			}
		}
		if run.Purpose == "research" {
			if run.CycleID == "" || run.PhaseID == "" || run.PhaseLimit <= 0 || run.PhaseLimit > PhaseMaximum(run.PhaseKind) || run.Fingerprint == "" || run.JobID == "" {
				return OtherCode("research_budget_required", "research requires a stable cycle, phase, fingerprint and bounded phase allowance")
			}
			if state.ResearchCycles == nil {
				state.ResearchCycles = map[string]*ResearchCycle{}
			}
			cycle = state.ResearchCycles[run.CycleID]
			if cycle == nil {
				cycle = &ResearchCycle{Phases: map[string]*ResearchPhase{}}
				state.ResearchCycles[run.CycleID] = cycle
			}
			phase = cycle.Phases[run.PhaseID]
			if phase == nil {
				phase = &ResearchPhase{Limit: run.PhaseLimit, Fingerprint: run.Fingerprint, Kind: run.PhaseKind}
				cycle.Phases[run.PhaseID] = phase
			}
			if phase.Limit != run.PhaseLimit || phase.Fingerprint != run.Fingerprint || phase.Kind != run.PhaseKind {
				return OtherCode("research_resume_mismatch", "research phase configuration differs from its durable reservation")
			}
			durableAttempt = phase.Jobs[run.JobID]
			if durableAttempt >= run.submissionLimit() {
				return OtherCode("research_case_attempt_budget", "case generation allowance exhausted; earlier reservations remain used")
			}
		}
		if run.Purpose == "production" && state.LegacyUnmetered {
			for legacyID := range proof.Models {
				if strings.HasPrefix(legacyID, "gemma-") {
					modelUsage(state, legacyID, now)
				}
			}
		}
		usage, reset := modelUsage(state, id, now)
		usage.expireMinute(now)
		if reset.IsZero() {
			return OtherCode("model_timezone_unavailable", "Pacific quota reset timezone is unavailable")
		}
		if usage.BlockedUntil.After(now) {
			return deferredModel(usage.BlockReason, usage.BlockedUntil)
		}
		if run.Purpose == "production" && usage.ResearchReservations > int64(math.Floor(float64(limits.RPD)*proof.ResearchPolicy.SharedFraction)) {
			return deferredModel("model_daily_allowance", reset)
		}
		if run.Purpose == "research" || run.Purpose == "corpus" {
			if usage.ResearchReservations >= researchAllowance(state, proof, id) {
				return deferredModel("research_daily_allowance", reset)
			}
		}
		if usage.Reservations+usage.LegacyCapacity >= limits.RPD {
			return deferredModel("model_daily_allowance", reset)
		}
		if retryAt := usage.minuteRetry(now, limits, inputTokens); !retryAt.IsZero() {
			return deferredModel("model_minute_allowance", retryAt)
		}
		at = now
		if state.NextGenerationAt.After(at) {
			return deferredModel("model_pacing", state.NextGenerationAt)
		}
		if run.Purpose == "research" {
			if cycle.Submissions >= 2000 || phase.Submissions >= phase.Limit {
				return deferredModel("research_submission_allowance", time.Time{})
			}
			if phase.Jobs == nil {
				phase.Jobs = map[string]int{}
			}
			phase.Jobs[run.JobID]++
			durableAttempt = phase.Jobs[run.JobID]
			cycle.Submissions++
			phase.Submissions++
		}
		if corpus != nil {
			if corpusJob == nil {
				corpusJob = &CorpusJob{InputSHA256: run.InputSHA256}
				corpus.Jobs[run.JobID] = corpusJob
			}
			corpusJob.Submissions++
			corpus.Submissions++
			durableAttempt = corpusJob.Submissions
		}
		state.NextGenerationAt = at.Add(delay)
		usage.RecentRequests = append(usage.RecentRequests, ModelRequest{SentAt: at, InputBytes: inputBytes, InputTokens: inputTokens})
		usage.Reservations++
		if run.Purpose == "research" || run.Purpose == "corpus" {
			usage.ResearchReservations++
		}
		if run.Purpose == "production" {
			state.LegacyUnmetered = false
		}
		return nil
	})
	return at, durableAttempt, inputTokens, err
}

func (s *modelStateOwner) reconcile(ctx context.Context, id string, reserved time.Time, actual int64, settled bool) *Error {
	if !settled {
		return nil
	}
	return s.update(ctx, func(state *ModelState, _ FreeTierEvidence, now time.Time) *Error {
		if state.Usage[id] == nil {
			return OtherCode("model_reservation_mismatch", "model result does not own a send reservation")
		}
		usage, _ := modelUsage(state, id, now)
		for i := range usage.RecentRequests {
			request := &usage.RecentRequests[i]
			if !request.SentAt.Equal(reserved) {
				continue
			}
			if !request.Settled {
				if actual > 0 {
					request.InputTokens = actual
					usage.PositiveInputReports++
					usage.MaxInputTokensPerByte = max(usage.MaxInputTokensPerByte, float64(actual)/float64(request.InputBytes))
				}
				request.Settled = true
			}
			return nil
		}
		if !reserved.Add(maxJobTimeout).After(now) {
			return nil
		}
		return OtherCode("model_reservation_mismatch", "model result does not own a send reservation")
	})
}

func (s *modelStateOwner) block(ctx context.Context, id, reason string, until time.Time) *Error {
	return s.update(ctx, func(state *ModelState, _ FreeTierEvidence, now time.Time) *Error {
		usage, _ := modelUsage(state, id, now)
		if until.After(usage.BlockedUntil) {
			usage.BlockedUntil = until
			usage.BlockReason = reason
		}
		return nil
	})
}

func PhaseMaximum(kind string) int {
	switch kind {
	case "pilot":
		return 48
	case "development":
		return 552
	case "acceptance":
		return 1200
	default:
		return 0
	}
}

func (s *modelStateOwner) validatePool(pool []ApprovedModel, proof FreeTierEvidence) *Error {
	if len(pool) > 3 {
		return OtherCode("model_pool_invalid", "approved model pool exceeds three models")
	}
	seen := map[string]bool{}
	for _, candidate := range pool {
		profile, ok := proof.Models[candidate.ID]
		if seen[candidate.ID] || !ok || !profile.CatalogVerified || profile.RPM <= 0 || profile.TPM <= 0 || profile.RPD <= 0 || !candidate.Parser && !candidate.Resolver || !s.validateQualification(candidate, nil) {
			return OtherCode("model_pool_invalid", "approved model pool contains an unqualified or duplicate model")
		}
		seen[candidate.ID] = true
	}
	for _, candidate := range pool {
		hasParser, hasResolver := false, false
		for _, member := range pool {
			if member.Qualification == candidate.Qualification {
				hasParser = hasParser || member.Parser
				hasResolver = hasResolver || member.Resolver
			}
		}
		if !hasParser || !hasResolver {
			return OtherCode("model_pool_invalid", "each approved qualification requires a parser and resolver")
		}
	}
	return nil
}
