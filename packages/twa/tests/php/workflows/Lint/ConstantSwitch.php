<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstantSwitch
{
    #[WorkflowMethod]
    public function run()
    {
        switch (2) {
            case 1:
                return time();
            default:
                return 0;
        }
    }
}
