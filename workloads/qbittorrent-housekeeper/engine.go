package main

import (
	"context"
	"fmt"
	"math"
	"path"
	"slices"
	"sort"
	"strings"
	"syscall"
	"time"
)

const (
	admittedTag = "retention-admitted"
	waitingTag  = "retention-waiting"
	rejectedTag = "retention-rejected"
	keepTag     = "retention-keep"
)

type snapshot struct {
	Healthy            bool      `json:"healthy"`
	LastAttempt        time.Time `json:"last_attempt"`
	LastSuccess        time.Time `json:"last_success"`
	LastError          string    `json:"last_error,omitempty"`
	Message            string    `json:"message"`
	TorrentCount       int       `json:"torrent_count"`
	Admitted           int       `json:"admitted"`
	Waiting            int       `json:"waiting"`
	Rejected           int       `json:"rejected"`
	Kept               int       `json:"kept"`
	Unmanaged          int       `json:"unmanaged"`
	AdmittedThisPoll   int       `json:"admitted_this_poll"`
	DeletionsRequested int       `json:"deletions_requested"`
	UsedBytes          int64     `json:"used_bytes"`
	ReservedBytes      int64     `json:"reserved_bytes"`
	CommittedBytes     int64     `json:"committed_bytes"`
	SoftCapBytes       int64     `json:"soft_cap_bytes"`
}

type item struct {
	torrent        torrent
	tags           map[string]bool
	blockAdmission bool
}

func newItem(t torrent) item {
	tags := make(map[string]bool)
	for _, tag := range strings.Split(t.Tags, ",") {
		if tag = strings.TrimSpace(tag); tag != "" {
			tags[tag] = true
		}
	}
	return item{torrent: t, tags: tags}
}

func (i *item) stop(ctx context.Context, a *api) error {
	if err := a.mutate(ctx, "stop", i.torrent.Hash); err != nil {
		return err
	}
	i.torrent.State = "stoppedDL"
	return nil
}
func (i *item) start(ctx context.Context, a *api) error {
	if err := a.mutate(ctx, "start", i.torrent.Hash); err != nil {
		return err
	}
	i.torrent.State = "downloading"
	return nil
}
func (i *item) add(ctx context.Context, a *api, tag string) error {
	if err := a.mutate(ctx, "addTags", i.torrent.Hash, "tags", tag); err != nil {
		return err
	}
	i.tags[tag] = true
	return nil
}
func (i *item) remove(ctx context.Context, a *api, tags ...string) error {
	var present []string
	for _, tag := range tags {
		if i.tags[tag] {
			present = append(present, tag)
		}
	}
	if len(present) == 0 {
		return nil
	}
	if err := a.mutate(ctx, "removeTags", i.torrent.Hash, "tags", strings.Join(present, ",")); err != nil {
		return err
	}
	for _, tag := range present {
		delete(i.tags, tag)
	}
	return nil
}

func reconcile(ctx context.Context, a *api, cfg config, now time.Time) (snapshot, error) {
	torrents, err := a.list(ctx)
	if err != nil {
		return snapshot{}, fmt.Errorf("list torrents: %w", err)
	}
	used, err := usedBytes(cfg.downloadPath)
	if err != nil {
		return snapshot{}, fmt.Errorf("measure storage: %w", err)
	}
	items := make([]item, len(torrents))
	var eligible []int
	for i, t := range torrents {
		items[i] = newItem(t)
		if !items[i].tags[keepTag] && pathsInside(t, cfg.downloadPath) && complete(t) && t.CompletionOn > 0 &&
			!math.IsNaN(t.Ratio) && !math.IsInf(t.Ratio, 0) && t.Ratio >= cfg.minRatio &&
			t.CompletionOn <= now.Unix() && now.Sub(time.Unix(t.CompletionOn, 0)) >= cfg.minAge {
			eligible = append(eligible, i)
		}
	}
	sort.SliceStable(eligible, func(i, j int) bool { return older(items[eligible[i]].torrent, items[eligible[j]].torrent) })
	if len(eligible) > 0 {
		for _, i := range eligible {
			if err := a.mutate(ctx, "delete", items[i].torrent.Hash, "deleteFiles", "true"); err != nil {
				return snapshot{}, err
			}
		}
		status := makeSnapshot(items, used, cfg.softCap, now)
		status.DeletionsRequested = len(eligible)
		status.Message = "eligible deletions submitted; admission deferred for a fresh storage measurement"
		return status, nil
	}
	for index := range items {
		i := &items[index]
		// A stop made during normalization must not erase the snapshot's original state.
		wasStopped := stopped(i.torrent.State)
		if !pathsInside(i.torrent, cfg.downloadPath) || (metadataReady(i.torrent) && i.torrent.Size > cfg.softCap) {
			if !wasStopped {
				if err := i.stop(ctx, a); err != nil {
					return snapshot{}, err
				}
			}
			if !i.tags[rejectedTag] {
				if err := i.add(ctx, a, rejectedTag); err != nil {
					return snapshot{}, err
				}
			}
			if err := i.remove(ctx, a, waitingTag, admittedTag); err != nil {
				return snapshot{}, err
			}
			continue
		}
		if !metadataReady(i.torrent) {
			continue
		}
		if i.tags[rejectedTag] {
			if !wasStopped {
				if err := i.stop(ctx, a); err != nil {
					return snapshot{}, err
				}
			}
			if err := i.add(ctx, a, waitingTag); err != nil {
				return snapshot{}, err
			}
			if err := i.remove(ctx, a, rejectedTag); err != nil {
				return snapshot{}, err
			}
		}
		if i.tags[admittedTag] {
			continue
		}
		if i.tags[waitingTag] {
			if !wasStopped {
				if err := i.stop(ctx, a); err != nil {
					return snapshot{}, err
				}
				i.blockAdmission = true
			}
			continue
		}
		if !wasStopped {
			if err := i.stop(ctx, a); err != nil {
				return snapshot{}, err
			}
			i.blockAdmission = true
		}
		if err := i.add(ctx, a, waitingTag); err != nil {
			return snapshot{}, err
		}
	}
	for index := range items {
		i := &items[index]
		if !i.tags[admittedTag] || !i.tags[waitingTag] || i.tags[rejectedTag] {
			continue
		}
		if !fits(items, index, used, cfg.softCap, nil) {
			if !stopped(i.torrent.State) {
				if err := i.stop(ctx, a); err != nil {
					return snapshot{}, err
				}
			}
			continue
		}
		if stopped(i.torrent.State) {
			if err := i.start(ctx, a); err != nil {
				return snapshot{}, err
			}
		}
		if err := i.remove(ctx, a, waitingTag); err != nil {
			return snapshot{}, err
		}
	}
	var candidates []int
	for i := range items {
		t := &items[i]
		if !t.blockAdmission && metadataReady(t.torrent) && t.torrent.Size <= cfg.softCap && t.tags[waitingTag] && !t.tags[admittedTag] && !t.tags[rejectedTag] {
			candidates = append(candidates, i)
		}
	}
	sort.SliceStable(candidates, func(i, j int) bool { return older(items[candidates[i]].torrent, items[candidates[j]].torrent) })
	admitted := 0
	for _, candidate := range candidates {
		i := &items[candidate]
		if !stopped(i.torrent.State) {
			continue
		}
		if fits(items, candidate, used, cfg.softCap, nil) {
			if err := i.add(ctx, a, admittedTag); err != nil {
				return snapshot{}, err
			}
			if err := i.start(ctx, a); err != nil {
				return snapshot{}, err
			}
			if err := i.remove(ctx, a, waitingTag, rejectedTag); err != nil {
				return snapshot{}, err
			}
			admitted++
			continue
		}
		eligible = nil
		for index, other := range items {
			if other.tags[admittedTag] && !other.tags[waitingTag] && !other.tags[rejectedTag] && !other.tags[keepTag] && pathsInside(other.torrent, cfg.downloadPath) && pressureMetadata(other.torrent, now) {
				eligible = append(eligible, index)
			}
		}
		sort.SliceStable(eligible, func(i, j int) bool {
			a, b := items[eligible[i]].torrent, items[eligible[j]].torrent
			if a.AddedOn != b.AddedOn {
				return a.AddedOn < b.AddedOn
			}
			return a.Hash < b.Hash
		})
		count := pressureEvictionCount(items, candidate, used, cfg.softCap, eligible)
		if count > 0 {
			for _, index := range eligible[:count] {
				if err := a.mutate(ctx, "delete", items[index].torrent.Hash, "deleteFiles", "true"); err != nil {
					return snapshot{}, err
				}
			}
			status := makeSnapshot(items, used, cfg.softCap, now)
			status.DeletionsRequested = count
			status.Message = "pressure evictions submitted; admission deferred for a fresh storage measurement"
			return status, nil
		}
		// The oldest waiting torrent must retain priority even if a newer one fits.
		break
	}
	status := makeSnapshot(items, used, cfg.softCap, now)
	status.AdmittedThisPoll = admitted
	status.Message = "policy reconciled"
	if status.Waiting > 0 {
		status.Message = "one or more torrents are waiting for reservation or filesystem capacity"
	}
	return status, nil
}

func makeSnapshot(items []item, used, cap int64, now time.Time) snapshot {
	status := snapshot{Healthy: true, LastAttempt: now, LastSuccess: now, TorrentCount: len(items), UsedBytes: used, SoftCapBytes: cap}
	var materialized int64
	for _, i := range items {
		switch {
		case i.tags[rejectedTag]:
			status.Rejected++
		case i.tags[admittedTag]:
			status.Admitted++
			status.ReservedBytes = add(status.ReservedBytes, i.torrent.Size)
			materialized = add(materialized, materializedBytes(i.torrent))
		case i.tags[waitingTag]:
			status.Waiting++
		default:
			status.Unmanaged++
		}
		if i.tags[keepTag] {
			status.Kept++
		}
	}
	status.CommittedBytes = add(max(used-materialized, 0), status.ReservedBytes)
	return status
}

func fits(items []item, candidate int, used, cap int64, evicted []int) bool {
	predicted := used
	for _, i := range evicted {
		predicted = max(predicted-materializedBytes(items[i].torrent), 0)
	}
	reserved := reservedBytes(items, candidate, evicted)
	var materialized int64
	for i, t := range items {
		if i == candidate || !t.tags[admittedTag] || t.tags[rejectedTag] || slices.Contains(evicted, i) {
			continue
		}
		materialized = add(materialized, materializedBytes(t.torrent))
	}
	materialized = add(materialized, materializedBytes(items[candidate].torrent))
	return reserved <= cap && predicted <= cap && add(max(predicted-materialized, 0), reserved) <= cap
}

func reservedBytes(items []item, candidate int, evicted []int) int64 {
	var reserved int64
	for i, t := range items {
		if i == candidate || (t.tags[admittedTag] && !t.tags[rejectedTag] && !slices.Contains(evicted, i)) {
			reserved = add(reserved, t.torrent.Size)
		}
	}
	return reserved
}

func pressureEvictionCount(items []item, candidate int, used, cap int64, eligible []int) int {
	for count := 0; count <= len(eligible); count++ {
		evicted := eligible[:count]
		if reservedBytes(items, candidate, evicted) <= cap {
			// Occupied or unexplained blocks must never enlarge the reservation-selected batch.
			if fits(items, candidate, used, cap, evicted) {
				return count
			}
			return 0
		}
	}
	return 0
}

func metadataReady(t torrent) bool {
	return t.Size > 0 && t.State != "metaDL" && t.State != "checkingResumeData"
}
func stopped(state string) bool {
	return strings.HasPrefix(state, "stopped") || strings.HasPrefix(state, "paused")
}
func validIdentity(t torrent) bool {
	return strings.TrimSpace(t.Hash) != "" && strings.TrimSpace(t.Hash) == t.Hash && strings.TrimSpace(t.State) == t.State
}
func complete(t torrent) bool {
	return validIdentity(t) && t.Size > 0 && t.Completed == t.Size && t.AmountLeft == 0 && t.Progress == 1 &&
		slices.Contains([]string{"uploading", "pausedup", "queuedup", "stalledup", "forcedup", "stoppedup"}, strings.ToLower(t.State))
}
func pressureMetadata(t torrent, now time.Time) bool {
	return validIdentity(t) && t.Size > 0 && t.Completed >= 0 && t.Completed <= t.Size && t.AmountLeft >= 0 && t.AmountLeft <= t.Size && t.Completed == t.Size-t.AmountLeft &&
		!math.IsNaN(t.Progress) && !math.IsInf(t.Progress, 0) && t.Progress >= 0 && t.Progress <= 1 && math.Abs(t.Progress-float64(t.Completed)/float64(t.Size)) <= 0.000001 &&
		t.AddedOn > 0 && t.AddedOn <= now.Unix() && slices.Contains([]string{"downloading", "forceddl", "queueddl", "stalleddl", "pauseddl", "stoppeddl", "uploading", "forcedup", "queuedup", "stalledup", "pausedup", "stoppedup"}, strings.ToLower(t.State))
}
func pathsInside(t torrent, root string) bool {
	root = path.Clean(root)
	inside := func(p string) bool {
		return path.IsAbs(p) && (path.Clean(p) == root || strings.HasPrefix(path.Clean(p), root+"/"))
	}
	return inside(t.SavePath) && (t.DownloadPath == "" || inside(t.DownloadPath))
}
func older(a, b torrent) bool {
	sortTime := func(t torrent) int64 {
		if t.CompletionOn > 0 {
			return t.CompletionOn
		}
		if t.AddedOn > 0 {
			return t.AddedOn
		}
		return math.MaxInt64
	}
	if left, right := sortTime(a), sortTime(b); left != right {
		return left < right
	}
	return a.Hash < b.Hash
}
func materializedBytes(t torrent) int64 { return min(max(t.Completed, 0), max(t.Size, 0)) }
func add(a, b int64) int64 {
	b = max(b, 0)
	if a > math.MaxInt64-b {
		return math.MaxInt64
	}
	return a + b
}
func usedBytes(path string) (int64, error) {
	var stats syscall.Statfs_t
	if err := syscall.Statfs(path, &stats); err != nil {
		return 0, err
	}
	if stats.Bfree > stats.Blocks || stats.Bsize < 0 {
		return 0, fmt.Errorf("invalid block counts or block size")
	}
	blocks, size := stats.Blocks-stats.Bfree, uint64(stats.Bsize)
	if size > 0 && blocks > math.MaxInt64/size {
		return 0, fmt.Errorf("usage overflow")
	}
	return int64(blocks * size), nil
}
