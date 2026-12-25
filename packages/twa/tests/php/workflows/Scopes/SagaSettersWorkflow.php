<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\CompensationException;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\Saga;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SagaSettersWorkflow
{
    private int $finished = 0;

    #[WorkflowMethod]
    public function run(bool $isParallel, bool $continues)
    {
        $saga = (new Saga())->setParallelCompensation($isParallel)->setContinueWithError($continues);
        $saga->addCompensation(static fn() => yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int'));
        $saga->addCompensation(function () {
            yield Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
            ++$this->finished;
        });
        try {
            yield $saga->compensate();
        } catch (CompensationException $e) {
            return ['compensation', $this->finished];
        } catch (ActivityFailure $e) {
            return ['activity', $this->finished];
        }

        return $this->finished;
    }
}
