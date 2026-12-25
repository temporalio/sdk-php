<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GivenCallableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [(new Doubler([self::class, 'next']))->apply(4), (new Doubler())->apply(4)];
    }

    public static function next(int $value): int
    {
        return $value + 1;
    }
}
