<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledWorkWorkflow
{
    private ?string $outcome = null;

    #[WorkflowMethod('Lab_CancelledWork')]
    public function run(string $effect)
    {
        $activity = Workflow::newActivityStub(LabActivity::class, ActivityOptions::new()->withStartToCloseTimeout(30));
        $scope = Workflow::async(function () use ($activity, $effect) {
            try {
                $this->outcome = yield $activity->work(4000, $effect);
            } catch (CanceledFailure) {
                $this->outcome = 'CanceledFailure';
            } catch (ActivityFailure) {
                $this->outcome = 'ActivityFailure';
            }
        });
        yield Workflow::timer(1);
        $scope->cancel();
        yield Workflow::await(fn(): bool => $this->outcome !== null);

        return $this->outcome;
    }
}
