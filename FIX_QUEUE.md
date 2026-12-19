# FIX_QUEUE (проход 3)

Источник: BATCH_TEST_REPORT.md (pass=119 fail=36).

## Переписать с нуля, lib.rs нет (10)
- W2-B053
- W2-B056
- W2-B059
- W2-B067
- W2-B068
- W2-B074
- W3-B013
- W3-B018
- W3-B025
- W3-B039

## Чинить компиляцию, lib есть, 0 тестов прошло (16)
- W2-B017
- W2-B018
- W2-B020
- W2-B025
- W2-B027
- W2-B035
- W2-B044
- W2-B047
- W2-B048
- W2-B050
- W2-B054
- W2-B055
- W2-B061
- W2-B065
- W2-B070
- W3-B032

## Чинить падающие тесты (10)
- W2-B024: passed=28 failed=3
- W2-B028: passed=39 failed=2
- W2-B030: passed=51 failed=1
- W2-B031: passed=36 failed=1
- W2-B039: passed=37 failed=4
- W2-B045: passed=8 failed=2
- W2-B051: passed=11 failed=2
- W2-B060: passed=23 failed=1
- W2-B073: passed=21 failed=3
- W3-B016: passed=24 failed=2

Команда фикс-сабу: чинить только batches/<id>/, лог ошибки — секция того же батча в BATCH_TEST_REPORT.md, потом cargo test в своей папке до зелёного.
