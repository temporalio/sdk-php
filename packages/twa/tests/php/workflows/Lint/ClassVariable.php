<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClassVariable
{
    #[WorkflowMethod]
    public function run()
    {
        $class = \PDO::class;
        return new $class('sqlite:state.sqlite');
    }
}
