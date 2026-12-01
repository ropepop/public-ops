package modelclient

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"os"
	"path/filepath"
)

const qualificationMinimumQuality = .5

// Qualifications bind a reviewed strategy bundle, allowing parser and resolver
// roles to pass together without claiming that the parser alone passed.
func (s *modelStateOwner) validateQualification(candidate ApprovedModel, binding *Run) bool {
	if candidate.Qualification == "legacy_baseline" {
		return candidate.ID == "gemma-4-31b-it" && (binding == nil || binding.Purpose != "corpus")
	}
	validHex := func(value string, size int) bool {
		raw, e := hex.DecodeString(value)
		return e == nil && len(raw) == size
	}
	if !validHex(candidate.Qualification, 32) {
		return false
	}
	path := filepath.Join(s.dir, "qualifications", candidate.Qualification+".json")
	stat, e := os.Lstat(path)
	if e != nil || !stat.Mode().IsRegular() || stat.Mode().Perm()&0027 != 0 || stat.Size() > 1<<20 {
		return false
	}
	raw, e := os.ReadFile(path)
	if e != nil {
		return false
	}
	sum := sha256.Sum256(raw)
	if hex.EncodeToString(sum[:]) != candidate.Qualification {
		return false
	}
	var receipt struct {
		Version int `json:"version"`
		Models  []struct {
			ID       string `json:"id"`
			Parser   bool   `json:"parser"`
			Resolver bool   `json:"resolver"`
		} `json:"models"`
		SourceRevision          string `json:"sourceRevision"`
		SourceSHA256            string `json:"sourceSha256"`
		PromptSHA256            string `json:"promptSha256"`
		CatalogSHA256           string `json:"catalogSha256"`
		InputSHA256             string `json:"inputSha256"`
		ReferenceSHA256         string `json:"referenceSha256"`
		OutputSHA256            string `json:"outputSha256"`
		IndependentReviewers    int    `json:"independentReviewers"`
		Adjudicated             bool   `json:"adjudicated"`
		UntouchedAcceptance     bool   `json:"untouchedAcceptance"`
		AcceptanceEpisodes      int    `json:"acceptanceEpisodes"`
		TerminalEpisodes        int    `json:"terminalEpisodes"`
		CompleteCorrect         int    `json:"completeCorrect"`
		CompleteScored          int    `json:"completeScored"`
		TruePositive            int    `json:"truePositive"`
		FalsePositive           *int   `json:"falsePositive"`
		UnscoredPublications    *int   `json:"unscoredPublications"`
		FalseNegative           *int   `json:"falseNegative"`
		ComparisonPolicy        string `json:"comparisonPolicy"`
		EvaluationEpisodes      int    `json:"evaluationEpisodes"`
		BaselineInputSHA256     string `json:"baselineInputSha256"`
		BaselineReferenceSHA256 string `json:"baselineReferenceSha256"`
		BaselineOutputSHA256    string `json:"baselineOutputSha256"`
	}
	if json.Unmarshal(raw, &receipt) != nil || len(receipt.Models) == 0 || len(receipt.Models) > 3 || !validHex(receipt.SourceRevision, 20) || receipt.IndependentReviewers < 2 || !receipt.Adjudicated || receipt.CompleteScored <= 0 || receipt.CompleteCorrect < 0 || receipt.CompleteCorrect > receipt.CompleteScored || receipt.TruePositive <= 0 || receipt.FalsePositive == nil || *receipt.FalsePositive < 0 || receipt.UnscoredPublications == nil || *receipt.UnscoredPublications < 0 || receipt.FalseNegative == nil || *receipt.FalseNegative < 0 {
		return false
	}
	for _, hash := range []string{receipt.SourceSHA256, receipt.PromptSHA256, receipt.CatalogSHA256, receipt.InputSHA256, receipt.ReferenceSHA256, receipt.OutputSHA256} {
		if !validHex(hash, 32) {
			return false
		}
	}
	if binding != nil && (binding.PromptSHA256 != receipt.PromptSHA256 || binding.Purpose == "corpus" && (binding.SourceRevision != receipt.SourceRevision || binding.CatalogSHA256 != receipt.CatalogSHA256)) {
		return false
	}
	precision := float64(receipt.TruePositive) / (float64(receipt.TruePositive) + float64(*receipt.FalsePositive) + float64(*receipt.UnscoredPublications))
	if receipt.Version == 3 {
		if receipt.ComparisonPolicy != "same128-gemma26-coverage-v1" || len(receipt.Models) != 1 || receipt.Models[0].ID != "gemma-4-26b-a4b-it" || !receipt.Models[0].Parser || !receipt.Models[0].Resolver || receipt.EvaluationEpisodes != 128 || receipt.TerminalEpisodes != 128 || receipt.AcceptanceEpisodes != 0 || receipt.UntouchedAcceptance || receipt.CompleteScored != 80 || receipt.TruePositive+*receipt.FalseNegative != 50 || receipt.BaselineInputSHA256 != receipt.InputSHA256 || receipt.BaselineReferenceSHA256 != receipt.ReferenceSHA256 || !validHex(receipt.BaselineOutputSHA256, 32) || binding != nil && binding.Purpose == "corpus" {
			return false
		}
		return (receipt.CompleteCorrect >= 17 && precision >= 6.0/14 && receipt.TruePositive >= 6 || receipt.TruePositive > 6) && candidate.ID == receipt.Models[0].ID && (!candidate.Parser || receipt.Models[0].Parser) && (!candidate.Resolver || receipt.Models[0].Resolver)
	}
	if receipt.Version != 2 || receipt.ComparisonPolicy != "" || !receipt.UntouchedAcceptance || receipt.AcceptanceEpisodes != 400 || receipt.TerminalEpisodes != 400 || receipt.CompleteScored > 400 || float64(receipt.CompleteCorrect)/float64(receipt.CompleteScored) < qualificationMinimumQuality || precision < qualificationMinimumQuality || float64(receipt.TruePositive)/(float64(receipt.TruePositive)+float64(*receipt.FalseNegative)) < qualificationMinimumQuality {
		return false
	}
	seen := map[string]bool{}
	included := false
	for _, model := range receipt.Models {
		if model.ID == "" || seen[model.ID] || !model.Parser && !model.Resolver {
			return false
		}
		seen[model.ID] = true
		if model.ID == candidate.ID && (!candidate.Parser || model.Parser) && (!candidate.Resolver || model.Resolver) {
			included = true
		}
	}
	return included
}

func (s *modelStateOwner) validateCorpus(state *ModelState, run Run) *Error {
	validHash := func(value string) bool { raw, e := hex.DecodeString(value); return e == nil && len(raw) == 32 }
	if run.CorpusID == "" || run.JobID == "" || run.BatchLimit < 1 || run.BatchLimit > 20000 || !validHash(run.CorpusSHA256) || !validHash(run.InputSHA256) || !validHash(run.Fingerprint) || !validHash(run.Qualification) || run.CycleID != "" || run.PhaseID != "" || run.PhaseKind != "" || run.PhaseLimit != 0 {
		return OtherCode("corpus_run_invalid", "qualified corpus processing requires a frozen bounded run and batch input")
	}
	parser, resolver := false, false
	for _, candidate := range state.Approved {
		if candidate.Qualification != run.Qualification || !s.validateQualification(candidate, &run) {
			continue
		}
		parser = parser || candidate.ID == run.ParserModel && candidate.Parser
		resolver = resolver || candidate.ID == run.ResolverModel && candidate.Resolver
	}
	if !parser || !resolver {
		return OtherCode("corpus_not_qualified", "corpus models and running source, prompt and catalog must match one approved qualification")
	}
	return nil
}
