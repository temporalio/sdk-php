<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SwitchFallthrough
{
    #[WorkflowMethod]
    public function run()
    {
        switch ('2') {
            case 1:
                return microtime(true);
            case 2:
            case 3:
                return time();
            default:
                return hrtime(true);
        }
    }
}
