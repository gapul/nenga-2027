test:
	python3 -B -m unittest
test-rollover:
	@python3 -B -m unittest -q test_rollover.RolloverTest.test_new_year
sunrise: sun.c
	$(CC) -o $@ $<
