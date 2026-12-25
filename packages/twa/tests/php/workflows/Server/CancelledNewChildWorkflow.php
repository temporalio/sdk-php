<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledNewChildWorkflow
{
    private ?string $outcome = null;

    #[WorkflowMethod('Lab_CancelledNewChild')]
    public function run()
    {
        $child = Workflow::newUntypedChildWorkflowStub('Lab_StubbornChild');
        $scope = Workflow::async(function () use ($child) {
            try {
                $this->outcome = yield $child->execute();
            } catch (CanceledFailure) {
                $this->outcome = 'CanceledFailure';
            } catch (ChildWorkflowFailure) {
                $this->outcome = 'ChildWorkflowFailure';
            }
        });
        yield Workflow::sideEffect(static fn(): int => 1);
        $scope->cancel();
        yield Workflow::await(fn(): bool => $this->outcome !== null);

        return $this->outcome;
    }
}
