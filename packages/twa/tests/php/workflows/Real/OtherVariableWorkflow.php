<?php

declare(strict_types=1);

namespace App\Real;

use Symfony\Component\Process\Exception\ProcessTimedOutException;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherVariableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Shop::activities()->deploy();
        } catch (\Throwable $failure) {
            if ($failure instanceof ProcessTimedOutException) {
                $failure = $failure->getPrevious();

                return $failure->isIdleTimeout();
            }
        }

        return 'done';
    }
}
