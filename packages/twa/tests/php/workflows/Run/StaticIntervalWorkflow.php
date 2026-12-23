<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticIntervalWorkflow
{
    public static string $period = '4 hour';

    #[WorkflowMethod('StaticInterval')]
    public function run()
    {
        yield Workflow::timer(self::$period);

        return 'woke';
    }
}
