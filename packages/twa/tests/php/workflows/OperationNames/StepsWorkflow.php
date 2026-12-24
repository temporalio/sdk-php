<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\LocalActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StepsWorkflow
{
    private const STEPS = [
        ['activity' => 'reserve', 'seconds' => 5],
        ['activity' => 'charge', 'seconds' => 10],
    ];

    #[WorkflowMethod]
    public function run()
    {
        $options = LocalActivityOptions::new()->withStartToCloseTimeout(5);
        foreach (self::STEPS as $step) {
            yield Workflow::executeActivity($step['activity'], [$step['seconds']], $options);
        }

        return 'done';
    }
}
