<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Support;

use Temporal\Api\Sdk\V1\EnhancedStackTrace;
use Temporal\Api\Sdk\V1\StackTrace;
use Temporal\Api\Sdk\V1\StackTraceFileLocation;
use Temporal\Api\Sdk\V1\StackTraceFileSlice;
use Temporal\Api\Sdk\V1\StackTraceSDKInfo;
use Temporal\Common\SdkVersion;
use Temporal\Internal\Support\StackRenderer;

#[\Testo\Codecov\Covers(StackRenderer::class)]
final class StackRendererTestCase
{
    private array $savedIgnorePaths;

    #[\Testo\Lifecycle\BeforeTest]
    public function saveIgnoredPaths(): void
    {
        (new \ReflectionMethod(StackRenderer::class, 'init'))->invoke(null);
        $this->savedIgnorePaths = (new \ReflectionProperty(StackRenderer::class, 'ignorePaths'))->getValue();
    }

    #[\Testo\Lifecycle\AfterTest]
    public function restoreIgnoredPaths(): void
    {
        (new \ReflectionProperty(StackRenderer::class, 'ignorePaths'))->setValue(null, $this->savedIgnorePaths);
    }

    public static function provideStackTraceWithDifferentPathTypes(): \Generator
    {
        yield 'directory with trailing slash' => [
            '/vendor/',
            [
                ['file' => '/vendor/package/file.php', 'line' => 10],
                ['file' => '/app/file.php', 'line' => 20],
            ],
            '/app/file.php:20',
        ];

        yield 'specific file path' => [
            '/vendor/specific.php',
            [
                ['file' => '/vendor/specific.php', 'line' => 10],
                ['file' => '/vendor/other.php', 'line' => 15],
                ['file' => '/app/file.php', 'line' => 20],
            ],
            "/vendor/other.php:15\n/app/file.php:20",
        ];

        yield 'Windows-style paths' => [
            'C:\\vendor\\',
            [
                ['file' => 'C:\\vendor\\package\\file.php', 'line' => 10],
                ['file' => 'C:\\app\\file.php', 'line' => 20],
            ],
            'C:\\app\\file.php:20',
        ];
    }

    public static function provideFunctionNameCombinations(): \Generator
    {
        yield 'function only' => [
            ['function' => 'testFunction'],
            'testFunction',
        ];

        yield 'static method call' => [
            ['class' => 'TestClass', 'type' => '::', 'function' => 'staticMethod'],
            'TestClass::staticMethod',
        ];

        yield 'instance method call' => [
            ['class' => 'TestClass', 'type' => '->', 'function' => 'instanceMethod'],
            'TestClass->instanceMethod',
        ];

        yield 'class without type' => [
            ['class' => 'TestClass', 'function' => 'method'],
            'TestClassmethod',
        ];

        yield 'type without class' => [
            ['type' => '::', 'function' => 'method'],
            '::method',
        ];
    }

    #[\Testo\Data\DataProvider('provideStackTraceWithDifferentPathTypes')]
    #[\Testo\Test]
    public function testRenderStringWithDifferentPathTypes(
        string $ignoredPath,
        array $stackTrace,
        string $expectedOutput,
    ): void {
        // Act
        StackRenderer::addIgnoredPath($ignoredPath);
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        \Testo\Assert::same($result, $expectedOutput);
    }

    #[\Testo\Data\DataProvider('provideFunctionNameCombinations')]
    #[\Testo\Test]
    public function testRenderProtoGeneratesFunctionNames(
        array $stackFrame,
        string $expectedFunctionName,
    ): void {
        // Arrange
        $stackTrace = [$stackFrame];

        // Act
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        $location = $result->getStacks()[0]->getLocations()[0];
        \Testo\Assert::same($location->getFunctionName(), $expectedFunctionName);
    }

    #[\Testo\Test]
    public function testAddIgnoredPathAddsPathToIgnoreList(): void
    {
        // Arrange
        $ignoredPath = '/vendor/path/';
        $stackTrace = [
            ['file' => '/vendor/path/file.php', 'line' => 10],
            ['file' => '/app/file.php', 'line' => 20],
        ];

        // Act
        StackRenderer::addIgnoredPath($ignoredPath);
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        $expected = '/app/file.php:20';
        \Testo\Assert::same($result, $expected);
    }

    #[\Testo\Test]
    public function testRenderStringWithEmptyStackTrace(): void
    {
        // Arrange
        $stackTrace = [];

        // Act
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        \Testo\Assert::same($result, '');
    }

    #[\Testo\Test]
    public function testRenderStringWithStackTraceWithoutFiles(): void
    {
        // Arrange
        $stackTrace = [
            ['function' => 'test', 'class' => 'TestClass'],
            ['function' => 'another'],
        ];

        // Act
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        \Testo\Assert::same($result, '');
    }

    #[\Testo\Test]
    public function testRenderStringWithBasicStackTrace(): void
    {
        // Arrange
        $stackTrace = [
            ['file' => '/app/file1.php', 'line' => 10],
            ['file' => '/app/file2.php', 'line' => 20],
            ['file' => '/app/file3.php'],
        ];

        // Act
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        $expected = "/app/file1.php:10\n/app/file2.php:20\n/app/file3.php:-";
        \Testo\Assert::same($result, $expected);
    }

    #[\Testo\Test]
    public function testRenderStringWithInternalFramesSkipped(): void
    {
        // Arrange
        $internalPath = '/internal/';
        $stackTrace = [
            ['file' => '/app/file1.php', 'line' => 10],
            ['file' => '/internal/file1.php', 'line' => 15],
            ['file' => '/internal/file2.php', 'line' => 25],
            ['file' => '/app/file2.php', 'line' => 20],
        ];

        // Act
        StackRenderer::addIgnoredPath($internalPath);
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        $expected = "/app/file1.php:10\n  ... skipped 2 internal frames\n/app/file2.php:20";
        \Testo\Assert::same($result, $expected);
    }

    #[\Testo\Test]
    public function testRenderStringWithConsecutiveInternalFrames(): void
    {
        // Arrange
        $internalPath1 = '/vendor/';
        $internalPath2 = '/internal/';
        $stackTrace = [
            ['file' => '/vendor/file1.php', 'line' => 10],
            ['file' => '/internal/file1.php', 'line' => 15],
            ['file' => '/app/file1.php', 'line' => 20],
        ];

        // Act
        StackRenderer::addIgnoredPath($internalPath1);
        StackRenderer::addIgnoredPath($internalPath2);
        $result = StackRenderer::renderString($stackTrace);

        // Assert
        $expected = "/app/file1.php:20";
        \Testo\Assert::same($result, $expected);
    }

    #[\Testo\Test]
    public function testRenderProtoWithEmptyStackTrace(): void
    {
        // Arrange
        $stackTrace = [];

        // Act
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        \Testo\Assert::instanceOf($result, EnhancedStackTrace::class);
        \Testo\Assert::instanceOf($result->getSdk(), StackTraceSDKInfo::class);
        \Testo\Assert::same($result->getSdk()->getName(), SdkVersion::SDK_NAME);
        \Testo\Assert::same($result->getSdk()->getVersion(), SdkVersion::getSdkVersion());
        \Testo\Assert::count($result->getSources(), 0);
        \Testo\Assert::count($result->getStacks(), 1);
        \Testo\Assert::count($result->getStacks()[0]->getLocations(), 0);
    }

    #[\Testo\Test]
    public function testRenderProtoWithBasicStackTrace(): void
    {
        // Arrange
        $stackTrace = [
            [
                'file' => __FILE__,
                'line' => 123,
                'function' => 'testMethod',
                'class' => 'TestClass',
                'type' => '::',
            ],
            [
                'file' => '/another/file.php',
                'line' => 456,
                'function' => 'anotherMethod',
            ],
        ];

        // Act
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        \Testo\Assert::instanceOf($result, EnhancedStackTrace::class);

        // Check SDK info
        $sdk = $result->getSdk();
        \Testo\Assert::same($sdk->getName(), SdkVersion::SDK_NAME);
        \Testo\Assert::same($sdk->getVersion(), SdkVersion::getSdkVersion());

        // Check sources contain the readable file
        $sources = $result->getSources();
        \Testo\Assert::true($sources->offsetExists(__FILE__));
        \Testo\Assert::instanceOf($sources[__FILE__], StackTraceFileSlice::class);
        \Testo\Assert::same($sources[__FILE__]->getLineOffset(), 0);
        \Testo\Assert::string($sources[__FILE__]->getContent())->contains('<?php');

        // Check stack traces
        $stacks = $result->getStacks();
        \Testo\Assert::count($stacks, 1);
        \Testo\Assert::instanceOf($stacks[0], StackTrace::class);

        // Check locations
        $locations = $stacks[0]->getLocations();
        \Testo\Assert::count($locations, 2);

        // First location
        $firstLocation = $locations[0];
        \Testo\Assert::instanceOf($firstLocation, StackTraceFileLocation::class);
        \Testo\Assert::same($firstLocation->getFilePath(), __FILE__);
        \Testo\Assert::same($firstLocation->getLine(), 123);
        \Testo\Assert::same($firstLocation->getFunctionName(), 'TestClass::testMethod');
        \Testo\Assert::false($firstLocation->getInternalCode());

        // Second location
        $secondLocation = $locations[1];
        \Testo\Assert::same($secondLocation->getFilePath(), '/another/file.php');
        \Testo\Assert::same($secondLocation->getLine(), 456);
        \Testo\Assert::same($secondLocation->getFunctionName(), 'anotherMethod');
        \Testo\Assert::false($secondLocation->getInternalCode());
    }

    #[\Testo\Test]
    public function testRenderProtoWithInternalCode(): void
    {
        // Arrange
        $internalPath = '/internal/';
        $stackTrace = [
            ['file' => '/internal/file.php', 'line' => 10, 'function' => 'internalMethod'],
            ['file' => '/app/file.php', 'line' => 20, 'function' => 'appMethod'],
        ];

        // Act
        StackRenderer::addIgnoredPath($internalPath);
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        $locations = $result->getStacks()[0]->getLocations();
        \Testo\Assert::count($locations, 2);

        // Internal location should be marked as internal
        \Testo\Assert::true($locations[0]->getInternalCode());
        \Testo\Assert::false($locations[1]->getInternalCode());

        // Sources should not contain internal files
        $sources = $result->getSources();
        \Testo\Assert::false($sources->offsetExists('/internal/file.php'));
    }

    #[\Testo\Test]
    public function testRenderProtoWithMissingFileInformation(): void
    {
        // Arrange
        $stackTrace = [
            ['function' => 'someFunction'],
            ['line' => 123, 'function' => 'anotherFunction'],
        ];

        // Act
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        $locations = $result->getStacks()[0]->getLocations();
        \Testo\Assert::count($locations, 2);

        // First location without file
        $firstLocation = $locations[0];
        \Testo\Assert::same($firstLocation->getFilePath(), '');
        \Testo\Assert::same($firstLocation->getLine(), 0);
        \Testo\Assert::same($firstLocation->getFunctionName(), 'someFunction');

        // Second location with line but no file
        $secondLocation = $locations[1];
        \Testo\Assert::same($secondLocation->getFilePath(), '');
        \Testo\Assert::same($secondLocation->getLine(), 123);
        \Testo\Assert::same($secondLocation->getFunctionName(), 'anotherFunction');
    }

    #[\Testo\Test]
    public function testRenderProtoHandlesUnreadableFiles(): void
    {
        // Arrange
        $nonExistentFile = '/path/to/nonexistent/file.php';
        $stackTrace = [
            ['file' => $nonExistentFile, 'line' => 10, 'function' => 'test'],
        ];

        // Act
        $result = StackRenderer::renderProto($stackTrace);

        // Assert
        $sources = $result->getSources();
        \Testo\Assert::true($sources->offsetExists($nonExistentFile));

        $fileSlice = $sources[$nonExistentFile];
        \Testo\Assert::string($fileSlice->getContent())->contains('Failed to read file');
    }

    #[\Testo\Test]
    public function testInitializationAddsTemporalInternalPath(): void
    {
        // Arrange
        $temporalInternalFile = \implode(DIRECTORY_SEPARATOR, [\dirname(__DIR__, 4), 'src', 'Internal', 'file.php']);
        $stackTrace = [
            ['file' => $temporalInternalFile, 'line' => 10],
            ['file' => '/app/file.php', 'line' => 20],
        ];

        // Act
        $result = StackRenderer::renderString($stackTrace);

        // Assert - Temporal internal files should be skipped by default
        $expected = "/app/file.php:20";
        \Testo\Assert::same($result, $expected);
    }
}
