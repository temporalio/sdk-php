<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Counter
{
    public function read(): int
    {
        return static::step();
    }

    private static function step(): int
    {
        return 1;
    }
}

final class FastCounter extends Counter
{
    private static function step(): int
    {
        return 2;
    }
}

#[WorkflowInterface]
final class PrivateStaticMethodWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new FastCounter())->read();
    }
}
