<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReleasedAfterCancelWorkflow
{
    private ?CancellationScopeInterface $offer = null;
    private bool $canceled = false;
    private bool $finished = false;

    #[WorkflowMethod('ReleasedAfterCancel')]
    public function run()
    {
        $finished = Workflow::await(fn(): bool => $this->finished);
        $process = Workflow::asyncDetached(function () {
            $result = yield from $this->process();
            $this->finished = true;

            return $result;
        });
        try {
            yield $finished;
        } catch (CanceledFailure) {
            $this->canceled = true;
            $this->offer?->cancel();
        }

        return yield $process;
    }

    private function process(): \Generator
    {
        $this->offer = Workflow::async(static fn() => yield Workflow::executeChildWorkflow('Offer', [], null, 'string'));
        $answer = Answer::from(yield $this->offer);
        if ($this->canceled) {
            yield Workflow::executeActivity('release');

            return 'canceled';
        }
        yield Workflow::executeActivity('charge');

        return $answer->value;
    }
}
