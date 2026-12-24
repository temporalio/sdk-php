<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BuiltInClassWorkflow
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $reflection = new \ReflectionClass(Counter::class);
        $list = new \ArrayObject([$name]);

        return [$reflection->getShortName(), $list->count(), new \ArrayObject([1]), \IntlChar::chr(65)];
    }
}
