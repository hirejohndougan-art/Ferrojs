// Calling a class constructor without `new` is a TypeError.
class Point {
  constructor(x) {
    this.x = x;
  }
}
print(new Point(1).x);
Point(2);
