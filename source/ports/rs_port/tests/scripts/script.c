char test_char(char character)
{
	return character;
}
short test_short(short num)
{
	return num;
}
int test_int(int num)
{
	return num;
}
long test_long(long num)
{
	return num;
}
float test_float(float num)
{
	return num;
}
double test_double(double num)
{
	return num;
}
long test_mixed_numbers(short s, int i, long l)
{
	return l + (long)i + (long)s;
}
int *foreign_ptr(void)
{
	static int value = 5;
	return &value;
}
int read_ptr(int *ptr)
{
	return *ptr;
}
