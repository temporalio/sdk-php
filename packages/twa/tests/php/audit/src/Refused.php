<?php

declare(strict_types=1);

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Refused
{
    #[WorkflowMethod]
    public function run()
    {
        $text = "abc";

        return similar_text("abc", "abd", $text);
    }
}
