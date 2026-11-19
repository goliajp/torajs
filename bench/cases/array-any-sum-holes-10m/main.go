// different: tagged elements but an untagged int64 accumulator; main.ts dispatches on both operands' tags and converts null with ToNumber
package main

import (
	"fmt"
	"os"
	"strconv"
)

const (
	tagHole uint8 = iota
	tagInt
	tagNull
	tagUndefined
)

type elem struct {
	v   int64
	tag uint8
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	pool, _ := strconv.ParseInt(os.Args[2], 10, 64)
	arr := make([]elem, pool)
	for j := int64(0); j < pool; j++ {
		if j%13 == 0 {
			continue
		}
		if j%5 == 0 {
			arr[j].tag = tagNull
		} else if j%11 == 0 {
			arr[j].tag = tagUndefined
		} else {
			arr[j] = elem{v: j, tag: tagInt}
		}
	}
	var total int64 = 0
	for i := int64(0); i < n; i++ {
		x := arr[i%pool]
		switch x.tag {
		case tagInt:
			total = total + x.v
		case tagNull:
			total = total + 0
		}
	}
	fmt.Println(total)
}
