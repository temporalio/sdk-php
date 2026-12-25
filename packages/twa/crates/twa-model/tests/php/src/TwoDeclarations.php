<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface FlowOnce
{
    #[WorkflowMethod]
    public function run();
}

if (\PHP_VERSION_ID >= 80400) {
    final class PlainTwice {}

    #[WorkflowInterface]
    final class AttributeTwice {}

    final class InterfaceTwice implements FlowOnce {}
} else {
    final class PlainTwice {}

    #[WorkflowInterface]
    final class AttributeTwice {}

    final class InterfaceTwice implements FlowOnce {}
}
