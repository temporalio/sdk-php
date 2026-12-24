<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedScopesWorkflow
{
    private array $log = [];

    #[WorkflowMethod]
    public function run()
    {
        $outer = Workflow::async(function () {
            $inner = Workflow::async(function () {
                try {
                    yield Workflow::timer(5);
                } catch (CanceledFailure $e) {
                    $this->log[] = 'inner';
                    throw $e;
                }
            });
            $detached = Workflow::asyncDetached(function () {
                yield Workflow::timer(3);
                $this->log[] = 'detached';
            });
            try {
                yield $inner;
            } catch (CanceledFailure $e) {
                $this->log[] = 'outer';
                yield $detached;
            }
        });
        yield Workflow::timer(1);
        $outer->cancel();
        yield Workflow::await(fn(): bool => count($this->log) === 3);

        return $this->log;
    }
}
