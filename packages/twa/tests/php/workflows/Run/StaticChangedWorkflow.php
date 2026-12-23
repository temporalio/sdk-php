<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticChangedWorkflow
{
    private static int $visits = 0;

    public static function reset(): void
    {
        self::$visits = 5;
    }

    #[WorkflowMethod('StaticChanged')]
    public function run()
    {
        yield Workflow::timer(1);

        return self::$visits;
    }
}
