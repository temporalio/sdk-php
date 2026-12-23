<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StaticReadWorkflow
{
    private static int $retryLimit = 3;

    #[WorkflowMethod('StaticRead')]
    public function run()
    {
        yield Workflow::timer(1);

        return [self::$retryLimit, StaticReadSettings::$label];
    }
}
