<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class NewParent
{
    #[Workflow\WorkflowMethod('Parent')]
    public function run(): \Generator
    {
        $scope = Workflow::async(function (): \Generator {
            try {
                yield Workflow::await(fn(): bool => false);
            } catch (CanceledFailure) {
            }
            try {
                yield Workflow::newChildWorkflowStub(Kid::class)->run();
            } catch (CanceledFailure) {
            }
        });
        $scope->cancel();
        try {
            yield $scope;
        } catch (CanceledFailure) {
        }
        yield Workflow::timer(1);
        return yield Workflow::newChildWorkflowStub(Kid::class)->run();
    }
}
