package main

import "fmt"

func round(seed int32) int32 {
	var items []int32
	for n := int32(0); n < 1000000; n++ {
		items = append(items, (n*7+seed)%1000)
	}
	var kept []int32
	for _, n := range items {
		if n%3 == 0 {
			kept = append(kept, n)
		}
	}
	var mapped []int32
	for _, n := range kept {
		mapped = append(mapped, n*2+1)
	}
	sum := int32(0)
	for _, n := range mapped {
		sum = (sum + n) % 1000003
	}
	return sum
}

func main() {
	total := int32(0)
	for seed := int32(0); seed < 20; seed++ {
		total = (total + round(seed)) % 1000003
	}
	fmt.Println(total)
}
