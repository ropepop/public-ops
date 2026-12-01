package main

import (
	"crypto/sha256"
	"encoding/binary"
	"fmt"
	"testing"
	"unicode/utf8"
)

func TestPreservesDeployedUnicode15_1(t *testing.T) {
	h := sha256.New()
	var b [4]byte
	for n := uint32(0); n < 0x110000; n++ {
		if !utf8.ValidRune(rune(n)) {
			continue
		}
		s := string(rune(n))
		f := fold(s)
		if f != s {
			binary.LittleEndian.PutUint32(b[:], n)
			h.Write(b[:])
			binary.LittleEndian.PutUint32(b[:], uint32(len(f)))
			h.Write(b[:])
			h.Write([]byte(f))
		}
	}
	if got := fmt.Sprintf("%x", h.Sum(nil)); got != "0000000000000000000000000000000000000000000000000000000000000000" {
		t.Fatal(got)
	}
}
