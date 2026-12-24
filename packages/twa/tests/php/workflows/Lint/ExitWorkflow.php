<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExitWorkflow
{
    #[WorkflowMethod]
    public function run(int $amount)
    {
        if ($amount > 5) {
            exit;
        }
        if ($amount > 3) {
            exit(1);
        }
        die('no amount');
    }
}
