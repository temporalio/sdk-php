<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PromiseArgumentsWorkflow
{
    #[WorkflowMethod]
    public function run(bool $known)
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $timer = Workflow::timer(5);
        $scope = Workflow::async(static fn() => yield Workflow::timer(6));
        $mixed = $known ? 'known' : $timer;

        return yield Workflow::executeActivity('a', [$timer, ['timer' => $timer, 'size' => 1], [$scope], $scope, $mixed, 'last'], $options);
    }
}
