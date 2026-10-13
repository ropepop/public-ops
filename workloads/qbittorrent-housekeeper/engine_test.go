package main

import "testing"

func capacityItem(size, completed int64, admitted bool) item {
	tag := waitingTag
	if admitted {
		tag = admittedTag
	}
	return newItem(torrent{Size: size, Completed: completed, Tags: tag})
}

func TestPressureCapacity(t *testing.T) {
	for _, test := range []struct {
		name      string
		items     []item
		candidate int
		used      int64
		eligible  []int
		count     int
		fits      bool
	}{
		{"initial minimum", []item{capacityItem(40, 40, true), capacityItem(60, 60, true), capacityItem(30, 0, false)}, 2, 100, []int{0, 1}, 1, false},
		{"unreclaimed", []item{capacityItem(60, 60, true), capacityItem(30, 0, false)}, 1, 100, []int{0}, 0, false},
		{"reclaimed", []item{capacityItem(60, 60, true), capacityItem(30, 0, false)}, 1, 60, []int{0}, 0, true},
		{"unexplained cannot enlarge", []item{capacityItem(40, 40, true), capacityItem(60, 60, true), capacityItem(30, 0, false)}, 2, 120, []int{0, 1}, 0, false},
		{"reserved downloads", []item{capacityItem(60, 40, true), capacityItem(30, 0, false)}, 1, 40, nil, 0, true},
		{"unrelated writes", []item{capacityItem(60, 0, true), capacityItem(30, 0, false)}, 1, 40, []int{0}, 0, false},
		{"initial batch", []item{capacityItem(20, 20, true), capacityItem(40, 40, true), capacityItem(40, 40, true), capacityItem(50, 0, false)}, 3, 100, []int{0, 1, 2}, 2, false},
		{"partial batch unreclaimed", []item{capacityItem(40, 40, true), capacityItem(40, 40, true), capacityItem(50, 0, false)}, 2, 100, []int{0, 1}, 0, false},
		{"partial batch reclaimed", []item{capacityItem(40, 40, true), capacityItem(40, 40, true), capacityItem(50, 0, false)}, 2, 80, []int{0, 1}, 1, false},
	} {
		t.Run(test.name, func(t *testing.T) {
			if got := pressureEvictionCount(test.items, test.candidate, test.used, 100, test.eligible); got != test.count {
				t.Fatalf("deletion count %d, want %d", got, test.count)
			}
			if got := fits(test.items, test.candidate, test.used, 100, nil); got != test.fits {
				t.Fatalf("current admission %v, want %v", got, test.fits)
			}
		})
	}
}
