package main

import (
	"fmt"
	"os"
	"strconv"
)

type Fail struct {
	message string
}

func trial(i int64) (result int64) {
	defer func() {
		if r := recover(); r != nil {
			result = int64(len(r.(*Fail).message))
		}
	}()
	panic(&Fail{"err" + strconv.FormatInt(i, 10)})
}

func main() {
	n, _ := strconv.ParseInt(os.Args[1], 10, 64)
	var total int64 = 0
	for i := int64(0); i < n; i++ {
		total = total + trial(i)
	}
	fmt.Println(total)
}
