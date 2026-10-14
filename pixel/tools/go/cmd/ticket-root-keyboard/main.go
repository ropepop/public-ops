//go:build linux || android

package main

import (
	"bytes"
	"os"
	"os/exec"
	"runtime"
	"strconv"
	"strings"
	"sync/atomic"
	"syscall"
	"time"
	"unsafe"
)

const deadlineDuration = 2700 * time.Millisecond
const poll = 10 * time.Millisecond

var keyNames = [...]string{
	"KEYCODE_0", "KEYCODE_1", "KEYCODE_2", "KEYCODE_3", "KEYCODE_4",
	"KEYCODE_5", "KEYCODE_6", "KEYCODE_7", "KEYCODE_8", "KEYCODE_9",
}

func init() {
	// Linux parent-death ownership follows the creating thread, which must stay alive.
	runtime.LockOSThread()
}

func bindParent(expected int) bool {
	_, _, err := syscall.RawSyscall6(syscall.SYS_PRCTL, 1, uintptr(syscall.SIGKILL), 0, 0, 0, 0)
	return err == 0 && os.Getppid() == expected
}

func erase(words []uint32) {
	// Retain the previous volatile buffer erasure without a C boundary.
	for i := range words {
		atomic.StoreUint32(&words[i], 0)
	}
}

func coordinate(value string) (int, bool) {
	value = strings.TrimLeft(value, " \t\n\r\v\f")
	number, err := strconv.ParseInt(value, 10, 64)
	return int(number), err == nil && number >= 0 && number <= 10000
}

func coordinates() (open *[2]int, input [2]int, ok bool) {
	var points [4]int
	var present [4]bool
	for args := os.Args[1:]; len(args) != 0; args = args[2:] {
		if len(args) < 2 {
			return nil, input, false
		}
		var index int
		switch args[0] {
		case "--open-x":
			index = 0
		case "--open-y":
			index = 1
		case "--input-x":
			index = 2
		case "--input-y":
			index = 3
		default:
			return nil, input, false
		}
		var valid bool
		points[index], valid = coordinate(args[1])
		if !valid {
			return nil, input, false
		}
		present[index] = true
	}
	if present[0] != present[1] || !present[2] || !present[3] {
		return nil, input, false
	}
	if present[0] {
		open = &[2]int{points[0], points[1]}
	}
	return open, [2]int{points[2], points[3]}, true
}

func settle(duration time.Duration, deadline time.Time) int {
	remaining := max(0, time.Until(deadline))
	time.Sleep(min(duration, remaining))
	if remaining < duration {
		return 54
	}
	return 0
}

type ownedChild struct {
	command *exec.Cmd
	done    chan error
	waited  bool
	err     error
}

func spawn(command *exec.Cmd) (*ownedChild, error) {
	command.Stdin, command.Stderr = os.Stdin, os.Stderr
	if command.Stdout == nil {
		command.Stdout = os.Stdout
	}
	command.SysProcAttr = &syscall.SysProcAttr{Pdeathsig: syscall.SIGKILL}
	if err := command.Start(); err != nil {
		return nil, err
	}
	child := &ownedChild{command: command, done: make(chan error, 1)}
	go func() { child.done <- command.Wait() }()
	return child, nil
}

func (child *ownedChild) exited() (bool, error) {
	if !child.waited {
		select {
		case child.err = <-child.done:
			child.waited = true
		default:
		}
	}
	return child.waited, child.err
}

func (child *ownedChild) stop() {
	_ = child.command.Process.Kill()
	if !child.waited {
		child.err = <-child.done
		child.waited = true
	}
}

func runInput(command *exec.Cmd, deadline time.Time, failure int) int {
	child, err := spawn(command)
	if err != nil {
		return failure
	}
	defer child.stop()
	for {
		if exited, err := child.exited(); exited {
			if err != nil {
				return failure
			}
			return 0
		}
		if code := settle(poll, deadline); code != 0 {
			return code
		}
	}
}

func inputCommand(args ...string) *exec.Cmd {
	command := exec.Command("/system/bin/input", args...)
	command.Args[0] = "input"
	return command
}

func tap(point [2]int, deadline time.Time, failure int) int {
	return runInput(inputCommand("tap", strconv.Itoa(point[0]), strconv.Itoa(point[1])), deadline, failure)
}

func keyboardHidden(deadline time.Time) int {
	const shownText = "mInputShown=true"
	const hiddenText = "mImeWindowVis=0"
	read, write, err := os.Pipe()
	if err != nil {
		return 46
	}
	defer read.Close()
	defer write.Close()
	command := exec.Command("/system/bin/dumpsys", "input_method")
	command.Args[0], command.Stdout = "dumpsys", write
	child, err := spawn(command)
	if err != nil {
		return 46
	}
	defer child.stop()
	_ = write.Close()
	fd := int(read.Fd())
	if syscall.SetNonblock(fd, true) != nil {
		return 46
	}
	var storage [1029]uint32
	buffer := unsafe.Slice((*byte)(unsafe.Pointer(&storage[0])), len(storage)*4)
	defer erase(storage[:])
	carry, shown, hidden, exited, successful := 0, false, false, false, false
	for {
		for {
			if !time.Now().Before(deadline) {
				return 54
			}
			count, err := syscall.Read(fd, buffer[carry:4096+len(shownText)])
			if err == syscall.EINTR {
				continue
			}
			if err == syscall.EAGAIN || err == syscall.EWOULDBLOCK || count == 0 && err == nil {
				break
			}
			if err != nil {
				return 46
			}
			total := carry + count
			end := bytes.IndexByte(buffer[:total], 0)
			if end < 0 {
				end = total
			}
			shown = shown || bytes.Contains(buffer[:end], []byte(shownText))
			hidden = hidden || bytes.Contains(buffer[:end], []byte(hiddenText))
			carry = min(total, len(shownText))
			copy(buffer[:carry], buffer[total-carry:total])
		}
		if exited {
			if !successful {
				return 46
			}
			if shown && !hidden {
				return 47
			}
			return 0
		}
		if done, err := child.exited(); done {
			exited, successful = true, err == nil
		} else if code := settle(poll, deadline); code != 0 {
			return code
		}
	}
}

func run() int {
	parent := os.Getppid()
	if parent <= 1 || !bindParent(parent) {
		return 55
	}
	deadline := time.Now().Add(deadlineDuration)
	open, input, ok := coordinates()
	if !ok {
		return 40
	}
	var storage [8]uint32
	digits := unsafe.Slice((*byte)(unsafe.Pointer(&storage[0])), len(storage)*4)
	defer erase(storage[:])
	count, err := os.Stdin.Read(digits[:31])
	if err != nil {
		return 41
	}
	length := bytes.IndexAny(digits[:count], "\x00\r\n")
	if length < 0 {
		length = count
	}
	if length < 2 || length > 8 {
		return 41
	}
	for _, digit := range digits[:length] {
		if digit < '0' || digit > '9' {
			return 41
		}
	}
	if open != nil {
		if code := tap(*open, deadline, 45); code != 0 {
			return code
		}
		if code := settle(250*time.Millisecond, deadline); code != 0 {
			return code
		}
	}
	if code := tap(input, deadline, 44); code != 0 {
		return code
	}
	if code := settle(300*time.Millisecond, deadline); code != 0 {
		return code
	}
	if code := keyboardHidden(deadline); code != 0 {
		return code
	}
	args := []string{"keyevent", "--delay", "20", "KEYCODE_MOVE_END"}
	for range 8 {
		args = append(args, "KEYCODE_DEL")
	}
	for _, digit := range digits[:length] {
		args = append(args, keyNames[digit-'0'])
	}
	erase(storage[:])
	if code := runInput(inputCommand(args...), deadline, 51); code != 0 {
		return code
	}
	return settle(100*time.Millisecond, deadline)
}

func main() { os.Exit(run()) }
