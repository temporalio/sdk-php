<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceParameterCaptureWorkflow
{
    #[WorkflowMethod('ReferenceParameterCapture')]
    public function run()
    {
        $total = 0;
        $change = $this->changer($total);
        yield Workflow::timer(1);
        $change();

        return $total;
    }

    private function changer(int &$value): \Closure
    {
        return static function () use (&$value): void {
            $value++;
        };
    }
}
