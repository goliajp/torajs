package main

import (
	"fmt"
	"os"
	"strconv"
)

type immediate struct {
	f   func(int64)
	arg int64
}

// the fifo immediate queue
var queue []immediate
var head int

func setImmediate(f func(int64), arg int64) {
	queue = append(queue, immediate{f, arg})
}

// each turn runs the immediates queued before it began
func runImmediates() {
	for head < len(queue) {
		for turn := len(queue) - head; turn > 0; turn-- {
			im := queue[head]
			head++
			if head == len(queue) {
				queue = queue[:0]
				head = 0
			}
			im.f(im.arg)
		}
	}
}

func chain(n int64) {
	var total int64
	var step func(int64)
	step = func(i int64) {
		total = total + i
		if i+1 < n {
			setImmediate(step, i+1)
		} else {
			fmt.Println(total)
		}
	}
	setImmediate(step, 0)
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	chain(n)
	runImmediates()
}
