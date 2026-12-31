package main

import (
	"fmt"
	"strconv"
	"strings"
)

func text() string {
	var words []string
	for n := 0; n < 200000; n++ {
		words = append(words, "w"+strconv.Itoa(n*7919%1009))
	}
	return strings.Join(words, " ")
}

func main() {
	counts := map[string]int32{}
	for _, word := range strings.Split(text(), " ") {
		counts[word]++
	}
	fmt.Println(int32(len(counts))*1000 + counts["w5"])
}
