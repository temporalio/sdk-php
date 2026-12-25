<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextIncrementWorkflow
{


    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $code = 'a9';
        $code++;

        return $code;
    }

}
