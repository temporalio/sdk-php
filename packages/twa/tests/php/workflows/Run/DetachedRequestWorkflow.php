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
final class DetachedRequestWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        Workflow::asyncDetached(static function () {
            return 1;
        });

        try {
            yield $activities->reserveCar('Ann');

            return 'D';
        } catch (CanceledFailure $e) {
            return 'C';
        }
    }
}
