package chatanalyzer

import (
	"math"
	"strconv"
	"strings"
)

type GoogleModel struct {
	Name                       string   `json:"name"`
	Version                    string   `json:"version"`
	DisplayName                string   `json:"displayName"`
	Description                string   `json:"description"`
	InputTokenLimit            int64    `json:"inputTokenLimit"`
	OutputTokenLimit           int64    `json:"outputTokenLimit"`
	SupportedGenerationMethods []string `json:"supportedGenerationMethods"`
	FreeTierEligible           *bool    `json:"freeTierEligible,omitempty"`
}

func normalizeModelName(name string) string {
	name = strings.TrimPrefix(strings.TrimSpace(name), "models/")
	if strings.EqualFold(name, "google:auto") {
		return "auto"
	}
	return name
}

func normalizeModelPolicy(policy string) string {
	policy = strings.ToLower(strings.TrimSpace(policy))
	if policy == "free_rpd_parameter" {
		return "gemma_parameter"
	}
	return policy
}

func normalizeProvider(provider, base string, nativeOllama bool) string {
	if nativeOllama {
		return "ollama"
	}
	provider = strings.ToLower(strings.TrimSpace(provider))
	if provider != "" {
		return provider
	}
	base = strings.ToLower(strings.TrimSpace(base))
	if strings.Contains(base, "generativelanguage.googleapis.com") {
		return "google"
	}
	if strings.Contains(base, "openrouter.ai") {
		return "openrouter"
	}
	return "openai"
}

func selectGoogleModel(models []GoogleModel, policy string) (GoogleModel, bool) {
	policy = strings.ToLower(policy)
	var best GoogleModel
	var bestRank [5]int64
	found := false
	for _, model := range models {
		name := strings.ToLower(normalizeModelName(model.Name))
		all := name + " " + strings.ToLower(model.DisplayName) + " " + strings.ToLower(model.Description)
		generates := false
		for _, method := range model.SupportedGenerationMethods {
			if strings.EqualFold(strings.TrimSpace(method), "generateContent") {
				generates = true
				break
			}
		}
		if !generates || !strings.Contains(all, "gem") {
			continue
		}
		blocked := false
		for _, word := range []string{"embedding", "imagen", "veo", "lyria", "tts", "aqa", "computer-use", "image generation", "native audio", "live", "robotics", "customtools"} {
			if strings.Contains(all, word) {
				blocked = true
				break
			}
		}
		if blocked || strings.Contains(policy, "gemini") && !strings.Contains(name, "gemini") || strings.Contains(policy, "gemma") && !strings.Contains(name, "gemma") || strings.Contains(policy, "verified_free") && (model.FreeTierEligible == nil || !*model.FreeTierEligible) {
			continue
		}
		capability := int64(1)
		switch {
		case strings.Contains(name, "gemma"):
			capability = 2
		case strings.Contains(name, "flash-lite"):
			capability = 3
		case strings.Contains(name, "flash"):
			capability = 4
		case strings.Contains(name, "pro"):
			capability = 5
		}
		parameters := modelParameters(all)
		if parameters == 0 {
			parameters = capability * 100
		}
		latest := int64(0)
		if strings.Contains(name, "latest") {
			latest = 1
		}
		rank := [5]int64{parameters, modelVersion(name), capability, model.InputTokenLimit/1024 + model.OutputTokenLimit/1024, latest}
		better := !found
		if found {
			comparison := 0
			for i := range rank {
				if rank[i] > bestRank[i] {
					comparison = 1
					break
				}
				if rank[i] < bestRank[i] {
					comparison = -1
					break
				}
			}
			better = comparison > 0 || comparison == 0 && normalizeModelName(model.Name) < normalizeModelName(best.Name)
		}
		if better {
			best, bestRank, found = model, rank, true
		}
	}
	return best, found
}

func modelDigits(text string, index int) int {
	for index < len(text) && text[index] >= '0' && text[index] <= '9' {
		index++
	}
	return index
}

func modelParameters(text string) int64 {
	best := int64(0)
	for i := 0; i < len(text); {
		if text[i] < '0' || text[i] > '9' {
			i++
			continue
		}
		end := modelDigits(text, i)
		if end+1 < len(text) && text[end] == '.' && text[end+1] >= '0' && text[end+1] <= '9' {
			end = modelDigits(text, end+1)
		}
		b := end
		for b < len(text) && strings.ContainsRune(" \t\n\r\f", rune(text[b])) {
			b++
		}
		boundary := b+1 >= len(text) || !(text[b+1] >= '0' && text[b+1] <= '9' || text[b+1] >= 'a' && text[b+1] <= 'z' || text[b+1] >= 'A' && text[b+1] <= 'Z')
		if b < len(text) && (text[b] == 'b' || text[b] == 'B') && boundary {
			value, err := strconv.ParseFloat(text[i:end], 64)
			if err == nil && !math.IsInf(value, 0) && !math.IsNaN(value) {
				value *= 100
				score := int64(-9223372036854775808)
				if value < 9223372036854775808.0 && !math.IsInf(value, 0) {
					score = int64(value)
				}
				best = max(best, score)
			}
			i = b + 1
		} else {
			i++
		}
	}
	return best
}

func modelVersion(name string) int64 {
	best := int64(0)
	for i := 0; i < len(name); {
		prefix := 0
		if strings.HasPrefix(name[i:], "gemini-") {
			prefix = 7
		} else if strings.HasPrefix(name[i:], "gemma-") {
			prefix = 6
		}
		if prefix == 0 || i+prefix >= len(name) || name[i+prefix] < '0' || name[i+prefix] > '9' {
			i++
			continue
		}
		start := i + prefix
		end := modelDigits(name, start)
		major, err := strconv.ParseInt(name[start:end], 10, 64)
		if err != nil {
			major = 9223372036854775807
		}
		minor := int64(0)
		if end+1 < len(name) && name[end] == '.' && name[end+1] >= '0' && name[end+1] <= '9' {
			start = end + 1
			end = modelDigits(name, start)
			minor, err = strconv.ParseInt(name[start:end], 10, 64)
			if err != nil {
				minor = 9223372036854775807
			}
		}
		best = max(best, major*100+minor)
		i = end
	}
	return best
}
