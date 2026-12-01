package config

import (
	"fmt"
	"strings"
	"time"
)

// LoadModelOnly never reads Telegram sessions/credentials, bot tokens or database identities.
func LoadModelOnly() (Config, error) {
	var c Config
	c.SatiksmeChatAnalyzerModelProvider = strings.ToLower(strings.TrimSpace(envOr("SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER", "google")))
	if c.SatiksmeChatAnalyzerModelProvider == "" {
		c.SatiksmeChatAnalyzerModelProvider = "google"
	}
	if c.SatiksmeChatAnalyzerModelProvider != "google" {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_PROVIDER must be google")
	}
	const base = "https://generativelanguage.googleapis.com/v1beta/openai"
	c.SatiksmeChatAnalyzerModelBaseURL = strings.TrimRight(strings.TrimSpace(envOr("SATIKSME_CHAT_ANALYZER_MODEL_BASE_URL", base)), "/")
	c.SatiksmeChatAnalyzerModelName = strings.TrimSpace(envOr("SATIKSME_CHAT_ANALYZER_MODEL_NAME", "auto"))
	c.SatiksmeChatAnalyzerGoogleModelsURL = strings.TrimRight(strings.TrimSpace(envOr("SATIKSME_CHAT_ANALYZER_GOOGLE_MODELS_URL", "https://generativelanguage.googleapis.com/v1beta/models")), "/")
	var err error
	if c.SatiksmeChatAnalyzerGoogleModelAuto, err = envOrBoolStrict("SATIKSME_CHAT_ANALYZER_GOOGLE_MODEL_AUTO", true); err != nil {
		return Config{}, err
	}
	if c.SatiksmeChatAnalyzerModelTimeout, err = envOrDurationStrict("SATIKSME_CHAT_ANALYZER_MODEL_TIMEOUT", 180*time.Second); err != nil {
		return Config{}, err
	}
	if native, err := envOrBoolStrict("SATIKSME_CHAT_ANALYZER_MODEL_NATIVE_OLLAMA", false); err != nil {
		return Config{}, err
	} else if native {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_NATIVE_OLLAMA is unsupported")
	}
	if c.SatiksmeChatAnalyzerModelCallDelay, err = envOrDurationStrict("SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY", 5*time.Second); err != nil {
		return Config{}, err
	}
	if c.SatiksmeChatAnalyzerGoogleAPIKey, err = envOrSecretFile("SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY", "SATIKSME_CHAT_ANALYZER_GOOGLE_API_KEY_FILE", ""); err != nil {
		return Config{}, err
	}
	if c.SatiksmeChatAnalyzerModelAPIKey, err = envOrSecretFile("SATIKSME_CHAT_ANALYZER_MODEL_API_KEY", "SATIKSME_CHAT_ANALYZER_MODEL_API_KEY_FILE", ""); err != nil {
		return Config{}, err
	}
	if c.SatiksmeChatAnalyzerModelAPIKey == "" {
		c.SatiksmeChatAnalyzerModelAPIKey = c.SatiksmeChatAnalyzerGoogleAPIKey
	}
	lower := strings.ToLower(c.SatiksmeChatAnalyzerModelBaseURL)
	if strings.Contains(lower, "openrouter.ai") || strings.Contains(lower, "ollama") || strings.Contains(lower, "satiksme_qwen") {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_BASE_URL must use the Google path")
	}
	lower = strings.ToLower(c.SatiksmeChatAnalyzerModelName)
	if strings.Contains(lower, "openrouter") || strings.Contains(lower, "qwen") {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_NAME is unsupported")
	}
	if c.SatiksmeChatAnalyzerModelTimeout <= 0 {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_TIMEOUT must be positive")
	}
	if c.SatiksmeChatAnalyzerModelCallDelay < 0 {
		return Config{}, fmt.Errorf("SATIKSME_CHAT_ANALYZER_MODEL_CALL_DELAY must not be negative")
	}
	return c, nil
}
