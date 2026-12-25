<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class Ghost
{
    #[Workflow\WorkflowMethod('Example')]
    public function run()
    {
        $scope = Workflow::async(function () {
            yield Workflow::timer(1);
        });
        $scope->cancel();
        try {
            yield $scope;
        } catch (\Throwable) {
        }
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        yield Workflow::executeActivity('beta', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
