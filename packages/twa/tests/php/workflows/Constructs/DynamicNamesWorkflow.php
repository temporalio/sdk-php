<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DynamicNamesWorkflow
{
    const STEP = 'large';

    #[WorkflowMethod('DynamicNames')]
    public function run(int $size)
    {
        $class = Weight::class;
        $weight = new $class(2);
        $timer = 'timer';
        yield Workflow::$timer(1);
        $method = $size > 2 ? 'large' : 'small';
        $length = strlen(...);
        $twice = self::twice(...);
        $parts = 'explode';
        $add = [$this, 'add'];
        $double = [self::class, 'twice'];

        $wait = Workflow::timer(...);
        yield $wait(1);

        return [$weight->value, $this->$method(1), $this->{self::STEP}(2), $length('abc'), $twice(4), $parts(',', 'a,b'), $add(1, 2), $double(5)];
    }

    private function large(int $value): int
    {
        return $value + 10;
    }

    private function small(int $value): int
    {
        return $value - 10;
    }

    private function add(int $left, int $right): int
    {
        return $left + $right;
    }

    private static function twice(int $value): int
    {
        return $value * 2;
    }
}
