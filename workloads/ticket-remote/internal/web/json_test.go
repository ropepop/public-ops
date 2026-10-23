package web

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"
)

func TestCurrentJSONGenericReusePreservesDecoderContract(t *testing.T) {
	for _, raw := range []string{`null`, `true`, `"\ud83d\ude00"`, `12`, `[1,null,{"x":2}]`, `{"x":1,"x":2}`, strings.Repeat("[", 127) + "0" + strings.Repeat("]", 127)} {
		t.Run(raw[:min(len(raw), 32)], func(t *testing.T) {
			var actual, expected any
			decoder := json.NewDecoder(strings.NewReader(raw))
			decoder.UseNumber()
			if err := decoder.Decode(&expected); err != nil {
				t.Fatal(err)
			}
			if err := decodeCurrentJSON([]byte(raw), &actual); err != nil || !reflect.DeepEqual(actual, expected) {
				t.Fatalf("generic JSON value or Number type changed: %v %v", actual, err)
			}
		})
	}
	for _, raw := range [][]byte{[]byte(`{"x":1} true`), []byte(`"\ud800"`), []byte(`"\udc00"`),
		[]byte(`"\ud800\u0041"`), []byte(`1e999`), []byte(`{"nested":[1e999]}`),
		[]byte(strings.Repeat("[", 128) + "0" + strings.Repeat("]", 128)), {0xff}, []byte(`{"x":`)} {
		var value any
		if decodeCurrentJSON(raw, &value) == nil || value != nil {
			t.Fatalf("invalid JSON reached the generic target: %q", raw)
		}
	}
	var concrete struct{ Value int }
	var target any = &concrete
	if err := decodeCurrentJSON([]byte(`{"Value":7}`), &target); err != nil || target != &concrete || concrete.Value != 7 {
		t.Fatalf("preinitialized interface lost concrete-pointer decoding: %v %v", target, err)
	}
	if err := decodeCurrentJSON([]byte(`{"Value":"wrong type"}`), &concrete); err == nil {
		t.Fatal("typed destination stopped rejecting an incompatible value")
	}
	for _, target := range []any{nil, (*any)(nil), 7} {
		if decodeCurrentJSON([]byte(`null`), target) == nil {
			t.Fatal("invalid destination stopped returning an error")
		}
	}
}
