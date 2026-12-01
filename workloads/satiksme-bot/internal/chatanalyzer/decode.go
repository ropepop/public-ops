package chatanalyzer

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"strings"
)

func decodeModelJSON(raw []byte, target any) error {
	decoder := json.NewDecoder(bytes.NewReader(raw))
	if err := decoder.Decode(target); err != nil {
		return err
	}
	if decoder.Decode(new(any)) != io.EOF {
		return errors.New("invalid trailing JSON")
	}
	return nil
}

// decodeAnswer rejects only answers the host cannot read; a readable pick of an unoffered row is handled by host checks.
func decodeAnswer(raw string) (Answer, error) {
	var wire struct {
		Kind string `json:"kind"`
		Now  *bool  `json:"now"`
		Pick []int  `json:"pick"`
	}
	start := strings.IndexByte(raw, '{')
	if start < 0 {
		return Answer{}, errors.New("answer has no JSON object")
	}
	if err := json.NewDecoder(strings.NewReader(raw[start:])).Decode(&wire); err != nil {
		return Answer{}, errors.New("invalid answer JSON or field type")
	}
	if (wire.Kind != "present" && wire.Kind != "clear" && wire.Kind != "none") || wire.Now == nil {
		return Answer{}, errors.New("answer needs kind and now")
	}
	return Answer{Kind: wire.Kind, Now: *wire.Now, Pick: wire.Pick}, nil
}

type CompletionResult struct {
	Answer    Answer  `json:"answer"`
	Content   string  `json:"content"`
	Selected  string  `json:"selected"`
	Error     *string `json:"error,omitempty"`
	requested string  // the model this request was sent to; Selected is the provider-reported name
}

func decodeCompletion(raw []byte, requested string) CompletionResult {
	result := CompletionResult{Selected: requested}
	var response struct {
		Model   string `json:"model"`
		Choices []struct {
			Message struct {
				Content string `json:"content"`
			} `json:"message"`
		} `json:"choices"`
	}
	if decodeModelJSON(raw, &response) != nil {
		message := "decode model response: invalid JSON or field type"
		result.Error = &message
		return result
	}
	if model := strings.TrimSpace(response.Model); model != "" {
		result.Selected = model
	}
	if len(response.Choices) == 0 {
		message := "model response had no choices"
		result.Error = &message
		return result
	}
	result.Content = strings.TrimSpace(response.Choices[0].Message.Content)
	var err error
	result.Answer, err = decodeAnswer(result.Content)
	if err != nil {
		message := fmt.Sprintf("%s (content_bytes=%d)", err, len(result.Content))
		result.Error = &message
	}
	return result
}
