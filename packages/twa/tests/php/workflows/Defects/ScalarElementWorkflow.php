<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ScalarElementWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $number = 1;
        $other = 5;
        try {
            return [$number, $number[0] = 2, $other];
        } catch (\Error $error) {
            return $error->getMessage();
        }
    }
}
