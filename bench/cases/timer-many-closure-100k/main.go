package main

import (
	"container/heap"
	"fmt"
	"os"
	"strconv"
	"time"
)

// nothing holds a timer after it is set, so the heap keeps them by value
type timer struct {
	when, seq uint64
	f         func(int64)
	arg       int64
}

type timerHeap []timer

func (h timerHeap) Len() int { return len(h) }
func (h timerHeap) Less(i, j int) bool {
	return h[i].when < h[j].when || (h[i].when == h[j].when && h[i].seq < h[j].seq)
}
func (h timerHeap) Swap(i, j int) { h[i], h[j] = h[j], h[i] }
func (h *timerHeap) Push(x any)   { *h = append(*h, x.(timer)) }
func (h *timerHeap) Pop() any {
	old := *h
	t := old[len(old)-1]
	*h = old[:len(old)-1]
	return t
}

var start = time.Now()
var timers timerHeap
var nextSeq uint64

func nowMs() uint64 {
	return uint64(time.Since(start).Milliseconds())
}

func setTimeout(f func(int64), delay uint64, arg int64) {
	heap.Push(&timers, timer{nowMs() + delay, nextSeq, f, arg})
	nextSeq++
}

// the loop: run the earliest timer once due, sleeping until it is
func runTimers() {
	for len(timers) > 0 {
		now := nowMs()
		if timers[0].when > now {
			time.Sleep(time.Duration(timers[0].when-now) * time.Millisecond)
			continue
		}
		t := heap.Pop(&timers).(timer)
		t.f(t.arg)
	}
}

func arm(n int64) {
	var total, fired int64
	fire := func(i int64) {
		total = total + i
		fired = fired + 1
		if fired == n {
			fmt.Println(total)
		}
	}
	for i := int64(0); i < n; i = i + 1 {
		setTimeout(fire, 1+uint64((i*7919)%4), i)
	}
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	arm(n)
	runTimers()
}
