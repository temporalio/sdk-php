<?php
interface Shape
{
    public string $name { get; }

    public function area((A&B)|null $a = null): ?int;
}

trait Named
{
    abstract protected function id(): int;

    public function title(): string
    {
        return 'a';
    }
}

trait Titled
{
    public function title(): string
    {
        return 'b';
    }
}

#[Attribute(1)]
abstract class Base implements Shape
{
    use Named, Titled {
        Named::title insteadof Titled;
        Titled::title as protected other;
        id as public;
    }

    public const int FIRST = 1, SECOND = 2;
    public $plain, $filled = 1;
    public string $name {
        get => 'a';
        set(string $value) {
            $this->name = $value;
        }
    }

    abstract function run(A&B $a);
}

final class Child extends Base
{
    use Countable;
}

enum Suit: string
{
    case Hearts = 'H';
}

enum Plain
{
    case One;
}
