<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledVersionWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $scope = Workflow::async(static function () {
            yield Workflow::timer(5);
        });
        $scope->cancel();

        try {
            yield Workflow::getVersion('change', Workflow::DEFAULT_VERSION, 1);

            return 'D';
        } catch (CanceledFailure $e) {
            return 'C';
        }
    }
}
