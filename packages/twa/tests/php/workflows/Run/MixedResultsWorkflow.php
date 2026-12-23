<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedResultsWorkflow
{
    #[WorkflowMethod('MixedResults')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(3);
        $count = Workflow::executeActivity('pay', [], $options, 'int');
        $label = Workflow::executeActivity('pay', [], $options, 'string');

        return [yield $count, yield $label];
    }
}
