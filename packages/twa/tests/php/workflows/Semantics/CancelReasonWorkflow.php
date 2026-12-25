<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelReasonWorkflow
{
    private CancellationScopeInterface $scope;

    #[WorkflowMethod('CancelReason')]
    public function run()
    {
        $this->scope = Workflow::async(static function () {
            try {
                yield Workflow::await(static fn() => false);
            } catch (\InvalidArgumentException $e) {
                return $e->getMessage();
            }
        });

        return yield $this->scope;
    }

    #[SignalMethod]
    public function stop(): void
    {
        $this->scope->cancel(new \InvalidArgumentException('stopped'));
    }
}
