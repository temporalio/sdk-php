<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OnCancelWorkflow
{
    private array $log = [];

    #[WorkflowMethod]
    public function run(bool $hasReason)
    {
        $scope = Workflow::async(static function () {
            yield Workflow::timer(5);

            return 1;
        });
        $same = $scope
            ->onCancel(function (?\Throwable $reason) {
                $this->log[] = $reason === null ? 'no reason' : $reason->getMessage();
            })
            ->onCancel(function () {
                $this->log[] = 'second';
            });
        $this->log[] = $scope->isDetached();
        $this->log[] = $scope->isCancelled();
        $scope->cancel($hasReason ? new \LogicException('stop') : null);
        $scope->cancel();
        $scope->onCancel(function () {
            $this->log[] = 'late';
        });
        $this->log[] = $same->isCancelled();
        yield Workflow::timer(1);

        return $this->log;
    }
}
