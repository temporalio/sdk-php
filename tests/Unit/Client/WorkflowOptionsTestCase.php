<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use Temporal\Client\WorkflowOptions;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Workflow\CompletionCallback;

final class WorkflowOptionsTestCase extends AbstractUnit
{
    public function testNexusFieldsDefaultToEmpty(): void
    {
        $options = new WorkflowOptions();

        self::assertNull($options->requestId);
        self::assertSame([], $options->completionCallbacks);
    }

    public function testWithRequestIdReturnsClone(): void
    {
        $original = new WorkflowOptions();
        $updated = $original->withRequestId('req-1');

        self::assertNotSame($original, $updated);
        self::assertNull($original->requestId);
        self::assertSame('req-1', $updated->requestId);
    }

    public function testWithRequestIdNullClearsOverride(): void
    {
        $options = (new WorkflowOptions())->withRequestId('req-1')->withRequestId(null);

        self::assertNull($options->requestId);
    }

    public function testWithNexusCompletionCallbackAccumulatesOnClone(): void
    {
        $original = new WorkflowOptions();
        $options = $original
            ->withNexusCompletionCallback('https://callback.example/done', ['Nexus-Operation-Token' => 'tok-1'])
            ->withNexusCompletionCallback('https://callback.example/other', []);

        self::assertSame([], $original->completionCallbacks);
        self::assertCount(2, $options->completionCallbacks);
        self::assertSame('https://callback.example/done', $options->completionCallbacks[0]->url);
        self::assertSame(['Nexus-Operation-Token' => 'tok-1'], $options->completionCallbacks[0]->headers);
        self::assertSame('https://callback.example/other', $options->completionCallbacks[1]->url);
        self::assertSame([], $options->completionCallbacks[1]->headers);
    }

    public function testWithCompletionCallbacksReplacesList(): void
    {
        $cb1 = new CompletionCallback('https://one.example', ['X-Token' => 't1']);
        $cb2 = new CompletionCallback('https://two.example');

        $options = (new WorkflowOptions())
            ->withNexusCompletionCallback('https://a', [])
            ->withCompletionCallbacks($cb1, $cb2);

        self::assertSame([$cb1, $cb2], $options->completionCallbacks);
    }
}
