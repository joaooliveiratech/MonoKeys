#!/bin/zsh
set -e
cd ${0:a:h}
output=../.build/tests
mkdir -p $output
flags=(-std=gnu11 -g -Wall -Werror -fsanitize=address,undefined -Istubs -I../keymap -I../.build/qmk/drivers/oled -Wno-unused-const-variable)
for half in left right; do
    is_left=$([[ $half == left ]] && echo true || echo false)
    for source in half ../keymap/screens; do
        clang $flags -DHALF=$half -DIS_LEFT=$is_left -c $source.c -o $output/$half-${source:t}.o
    done
done
halves=($output/{left,right}-{half,screens}.o)
clang $flags screens_test.c $halves -o $output/screens_test
clang $flags bridge.c $halves -o $output/bridge
$output/screens_test
