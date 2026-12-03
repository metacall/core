class TestClass:
    hi = "there!"
    hi2 = "x"

    @staticmethod
    def hi_function():
        return "there!";
    def get_hi(self):
        return self.hi;

def test_class():
    return TestClass
def test_object():
    return TestClass()
def return_the_argument_py(argument):
    return argument
def test_function_with_args():
    def concat(a, b):
        return a + b
    return concat
def class_name(cls):
    return cls.__name__
