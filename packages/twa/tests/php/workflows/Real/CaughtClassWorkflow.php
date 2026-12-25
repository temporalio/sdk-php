<?php

declare(strict_types=1);

namespace App\Real;

use Symfony\Component\Process\Exception\ProcessTimedOutException;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtClassWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Shop::activities()->deploy();
        } catch (ProcessTimedOutException $failure) {
            return $failure->getExceededTimeout();
        } catch (\Throwable) {
            return 'failed';
        }

        return 'done';
    }
}
