<?php

declare(strict_types=1);

namespace App\Run;

use App\Activities;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QueuedRequestWorkflow
{
    #[WorkflowMethod]
    public function run(bool $pause): \Generator
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $scope = Workflow::async(static function () use ($activities) {
            yield $activities->reserveCar('Ann');
        });
        if ($pause) {
            yield Workflow::timer(1);
        }

        $request = $activities->bookHotel('Ann');
        $scope->cancel();

        try {
            yield $request;

            return 'D';
        } catch (CanceledFailure $e) {
            return 'C';
        }
    }
}
