<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledScope
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $greeting = Workflow::newActivityStub(Greeting::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $scope = Workflow::async(static function () use ($greeting, $name) {
            return yield $greeting->greet($name);
        });
        $scope->cancel();
        try {
            return yield $scope;
        } catch (CanceledFailure $failure) {
            return 'cancelled';
        }
    }
}
