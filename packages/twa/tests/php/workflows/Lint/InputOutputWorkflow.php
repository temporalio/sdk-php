<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InputOutputWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $text = file_get_contents('config.json');
        $connection = new \PDO('sqlite::memory:');

        return [$text, $connection];
    }
}
